//! Imported types: another module's values, constructors and aliases, read from its
//! interface (its frozen `TypeTable`) and converted into variables per use, as Elm converts a
//! foreign annotation at each use (`compiler/src/Type/Solve.hs:114`, `CForeign`, by
//! `srcTypeToVariable`, `:502`). A use's quantifiers or parameters become fresh variables, and
//! a subterm the table shares is converted once per use (`begin_import`).
//!
//! Ground types (no variable, a bit the interface computed when frozen) are converted once per
//! module and shared by every use, as are records' ground field ranges, so a use of a large
//! imported type costs its variable part only.

use super::*;

impl<'a> Infer<'a> {
    /// Converts type `t` of module `m`'s interface. Its variables are `subst`'s (quantifiers,
    /// or a union's or alias's parameters by name); ground parts are converted once per module
    /// and shared, the rest per use (`memo`, so a shared subterm stays shared). `depth` counts
    /// from the converted type's root (plan E6-D7); past [`MAX_TYPE_DEPTH`] the rest is the
    /// poison type and the cut is flagged for the caller holding a span. An interface's
    /// declared types are within the depth (its builder measures them), but a frozen scheme is
    /// a DAG whose shared nodes are not measured again where they are reused, so its tree can
    /// be deeper. The rebuild per view is kept apart from [`Infer::instantiate`]'s by
    /// measurement (see there).
    pub(super) fn import_type(&mut self, m: ModuleId, t: TypeId, subst: &Subst, depth: u32) -> Var {
        let table: &'a TypeTable = &self.ifaces[&m].types;
        let (ground, fields_ground) = table.ground_bits(t);
        if ground && let Some(&v) = self.conv_ground.get(&(m, t)) {
            return v;
        }
        // This use's conversion of `t`, if made (quantifiers are set at its start).
        if let Some(v) = self.imp.get(t) {
            return v;
        }
        if depth >= MAX_TYPE_DEPTH {
            return self.cut_here();
        }
        // I5: each imported node converted (a ground one once per module, the rest per use)
        // brings its own allowance, as a node of the module does, for itself and each of its
        // children (walks over it follow edges: a record's fields may share one variable).
        // An import's size is not the module's to pay for.
        self.work += 1;
        let edges = match table.view(t) {
            TypeView::Fn(..) => 2,
            TypeView::App(_, xs) | TypeView::Tuple(xs) => xs.len() as u64,
            TypeView::VarApp(_, xs) => xs.len() as u64 + 1,
            TypeView::Record { fields, .. } => fields.len() as u64 + 1,
            _ => 0,
        };
        self.budget += crate::WORK_PER_NODE * (1 + edges);
        let v = match table.view(t) {
            TypeView::Var { name, .. } => match subst.get(name) {
                Some(v) => v,
                None => self.fresh(Content::Error),
            },
            TypeView::Error => self.fresh(Content::Error),
            TypeView::Unit => self.unit_node,
            TypeView::Alias { actual, .. } => self.import_type(m, actual, subst, depth + 1),
            TypeView::Fn(a, b) => {
                let a = self.import_type(m, a, subst, depth + 1);
                let b = self.import_type(m, b, subst, depth + 1);
                self.node(Content::Fn(a, b))
            }
            TypeView::App(c, xs) => {
                let xs: Vec<Var> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                self.app(c, &xs)
            }
            TypeView::Tuple(xs) => {
                let xs: Vec<Var> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                let members = self.range(&xs);
                self.node(Content::Tuple(members))
            }
            TypeView::VarApp(f, xs) => {
                let xs: Vec<Var> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                let f = self.import_type(m, f, subst, depth + 1);
                self.var_app(f, &xs)
            }
            TypeView::Record { fields, ext, .. } => {
                let tail = match ext {
                    Some(e) => self.import_type(m, e, subst, depth + 1),
                    None => self.empty_record,
                };
                if fields.is_empty() {
                    tail
                } else if fields_ground && (ext.is_none() || self.alias_use.is_none()) {
                    // Ground fields: one range for every use (an instance unifies by range).
                    let range = match self.conv_fields.get(&(m, t)) {
                        Some(&r) => r,
                        None => {
                            let fs: Vec<(Symbol, Var)> = fields
                                .iter()
                                .map(|&(f, x)| (f, self.import_type(m, x, subst, depth + 1)))
                                .collect();
                            let r = self.record(fs, self.empty_record);
                            let Content::Record(range, _) = self.content[r] else {
                                unreachable!("a record of fields")
                            };
                            self.conv_fields.insert((m, t), range);
                            range
                        }
                    };
                    self.sub_record(range, tail, true)
                } else {
                    let fs: Vec<(Symbol, Var)> = fields
                        .iter()
                        .map(|&(f, x)| (f, self.import_type(m, x, subst, depth + 1)))
                        .collect();
                    match self.alias_use {
                        // What is given to an alias may be no record.
                        Some(at) => self.extended(fs, tail, at),
                        None => self.record(fs, tail),
                    }
                }
            }
        };
        if ground {
            self.conv_ground.insert((m, t), v);
        } else {
            self.imp.set(t, v);
        }
        v
    }

    /// Starts one use's conversion of types of module `m`'s interface: a new generation of
    /// the per-`TypeId` scratch, which holds the use's conversions (a shared subterm converted
    /// once) and, set first, its quantifiers' fresh variables. No map is built per use.
    pub(super) fn begin_import(&mut self, m: ModuleId) {
        self.imp.clear();
        let n = self.ifaces[&m].types.len();
        self.imp.grow(n, Var::PLACEHOLDER);
    }

    /// A use of another module's value or method: a fresh instance of its scheme, the
    /// quantifiers' copies recorded as the use's row (in scheme order), its context pending
    /// on them.
    pub(super) fn import_value(&mut self, e: ExprId, g: nuni_ir::GlobalRef, at: ByteRange) -> Var {
        let Some(&iface) = self.ifaces.get(&g.module) else { return self.fresh(Content::Error) };
        let i = g.item.index() as usize;
        let scheme = match g.item.kind() {
            ItemKind::Method => iface.methods.get(i).map(|m| m.scheme),
            _ => iface.values.get(i).map(|v| v.scheme),
        };
        let Some(scheme) = scheme else { return self.fresh(Content::Error) };
        if self.over_budget(at) {
            return self.fresh(Content::Error);
        }
        let quants = iface.quantifiers(scheme);
        let fresh = self.flexes(quants.len());
        self.need_all(iface.context(scheme), &fresh, at);
        let t = self.import_scheme(g.module, scheme, &fresh);
        self.report_cut(at);
        if !fresh.is_empty() {
            self.inst.push((e, fresh));
        }
        t
    }

    /// The type of scheme `scheme` of module `m`'s interface with its quantifiers replaced by
    /// `images`.
    pub(super) fn import_scheme(&mut self, m: ModuleId, scheme: Scheme, images: &[Var]) -> Var {
        let iface = self.ifaces[&m];
        self.begin_import(m);
        for (&q, &f) in iface.quantifiers(scheme).iter().zip(images) {
            self.imp.set(q, f);
        }
        let subst = Subst { names: &[], vars: &[] };
        self.import_type(m, scheme.ty, &subst, 0)
    }

    /// Another module's constructor (a union's, or a record alias's) at a fresh instance, as
    /// [`Infer::ctor_parts`].
    pub(super) fn import_ctor_parts(
        &mut self,
        g: nuni_ir::GlobalRef,
    ) -> Option<(Vec<Var>, Vec<Var>, Var)> {
        let iface = *self.ifaces.get(&g.module)?;
        let (params, arg_types, con_params): (&[Symbol], Vec<TypeId>, Option<Symbol>) =
            match g.item.kind() {
                ItemKind::Ctor => {
                    let ctor = iface.ctors.get(g.item.index() as usize)?;
                    let union = iface.unions.get(ctor.union as usize)?;
                    (&union.params, ctor.args.clone(), Some(union.name))
                }
                ItemKind::Alias => {
                    let alias = iface.aliases.get(g.item.index() as usize)?;
                    let order = alias.record_fields.as_ref()?;
                    let TypeView::Record { fields, .. } =
                        iface.types.view(iface.types.unalias(alias.body))
                    else {
                        return None;
                    };
                    let args = order
                        .iter()
                        .map(|&f| {
                            fields.binary_search_by_key(&f, |&(n, _)| n).ok().map(|i| fields[i].1)
                        })
                        .collect::<Option<Vec<_>>>()?;
                    (&alias.params, args, None)
                }
                _ => return None,
            };
        let vars = self.flexes(params.len());
        let subst = Subst { names: params, vars: &vars };
        self.begin_import(g.module);
        let args: Vec<Var> =
            arg_types.iter().map(|&a| self.import_type(g.module, a, &subst, 0)).collect();
        let result = match con_params {
            Some(name) => {
                let con = TyCon {
                    author: iface.canonical.author,
                    project: iface.canonical.project,
                    module: iface.canonical.module,
                    name,
                };
                self.app(con, &vars)
            }
            None => {
                let alias = &iface.aliases[g.item.index() as usize];
                self.import_type(g.module, alias.body, &subst, 0)
            }
        };
        Some((vars, args, result))
    }

    /// Another module's alias applied to annotations at `depth`: its body with the parameters
    /// replaced. The arguments are converted a level down, so the depth runs through a chain
    /// alternating local and imported aliases; the body converts from 0 (plan E6-D7).
    pub(super) fn import_alias(
        &mut self,
        g: nuni_ir::GlobalRef,
        args: nuni_ir::Range<AnnId>,
        rigids: &mut HashMap<Symbol, Var>,
        depth: u32,
        at: ByteRange,
    ) -> Var {
        let Some(&iface) = self.ifaces.get(&g.module) else { return self.fresh(Content::Error) };
        let Some(alias) = iface.aliases.get(g.item.index() as usize) else {
            return self.fresh(Content::Error);
        };
        let hir = self.hir;
        let arg_types: Vec<Var> =
            hir.ids(args).map(|a| self.annotation_type(a, rigids, depth + 1)).collect();
        let subst = Subst { names: &alias.params, vars: &arg_types };
        self.begin_import(g.module);
        let outer = self.alias_use.replace(at);
        let t = self.import_type(g.module, alias.body, &subst, 0);
        self.alias_use = outer;
        t
    }
}

/// The variables of an imported type: by `TypeId` (a scheme's quantifiers) or by name (a
/// union's or alias's parameters).
pub(super) struct Subst<'s> {
    pub(super) names: &'s [Symbol],
    pub(super) vars: &'s [Var],
}

impl Subst<'_> {
    /// The variable a named parameter stands for (a quantifier's is set in the use's
    /// scratch, [`Infer::begin_import`]).
    pub(super) fn get(&self, name: Option<Symbol>) -> Option<Var> {
        let n = name?;
        self.names.iter().position(|&p| p == n).map(|i| self.vars[i])
    }
}
