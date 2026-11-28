//! Imported types: interface `TypeId`s converted into variables once per use, shared ground
//! types kept shared, quantifiers and parameters substituted.

use super::*;

impl<'a> Infer<'a> {
    /// Whether each type of module `m`'s interface table reaches no variable: one pass, as
    /// children precede parents in every table.
    pub(super) fn ground_of(&mut self, m: ModuleId, t: TypeId) -> bool {
        self.ground_bits(m, t).0
    }

    /// [`Infer::ground_of`], and for a record whether its fields all are ground.
    pub(super) fn ground_bits(&mut self, m: ModuleId, t: TypeId) -> (bool, bool) {
        self.ifaces[&m].types.ground_bits(t)
    }

    /// Converts type `t` of module `m`'s interface. Its variables are `subst`'s (quantifiers,
    /// or a union's or alias's parameters by name); ground parts are converted once per module
    /// and shared, the rest per use (`memo`, so a shared subterm stays shared).
    pub(super) fn import_type(&mut self, m: ModuleId, t: TypeId, subst: &Subst, depth: u32) -> u32 {
        let ground = self.ground_of(m, t);
        if ground && let Some(&v) = self.conv_ground.get(&(m, t)) {
            return v;
        }
        // This use's conversion of `t`, if made (quantifiers are set at its start).
        if self.imp_mark[t.0 as usize] == self.imp_epoch {
            return self.imp_val[t.0 as usize];
        }
        if depth >= MAX_TYPE_DEPTH {
            return self.fresh(Content::Error);
        }
        // I5: each imported node converted (a ground one once per module, the rest per use)
        // brings its own allowance, as a node of the module does, for itself and each of its
        // children (walks over it follow edges: a record's fields may share one variable).
        // An import's size is not the module's to pay for.
        self.work += 1;
        let table: &'a TypeTable = &self.ifaces[&m].types;
        let edges = match table.view(t) {
            TypeView::Fn(..) => 2,
            TypeView::App(_, xs) | TypeView::Tuple(xs) => xs.len() as u64,
            TypeView::Record { fields, .. } => fields.len() as u64 + 1,
            _ => 0,
        };
        self.budget += 64 * (1 + edges);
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
                let xs: Vec<u32> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                self.app(c, &xs)
            }
            TypeView::Tuple(xs) => {
                let xs: Vec<u32> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                let (start, len) = self.range(&xs);
                self.node(Content::Tuple(start, len))
            }
            TypeView::Record { fields, ext, .. } => {
                let tail = match ext {
                    Some(e) => self.import_type(m, e, subst, depth + 1),
                    None => self.empty_record,
                };
                if fields.is_empty() {
                    tail
                } else if self.ground_bits(m, t).1 {
                    // Ground fields: one range for every use (an instance unifies by range).
                    let (start, len) = match self.conv_fields.get(&(m, t)) {
                        Some(&r) => r,
                        None => {
                            let fs: Vec<(Symbol, u32)> = fields
                                .iter()
                                .map(|&(f, x)| (f, self.import_type(m, x, subst, depth + 1)))
                                .collect();
                            let r = self.record(fs, self.empty_record);
                            let Content::Record(start, len, _) = self.content[r as usize] else {
                                unreachable!("a record of fields")
                            };
                            self.conv_fields.insert((m, t), (start, len));
                            (start, len)
                        }
                    };
                    self.sub_record(start, len, tail, true)
                } else {
                    let fs: Vec<(Symbol, u32)> = fields
                        .iter()
                        .map(|&(f, x)| (f, self.import_type(m, x, subst, depth + 1)))
                        .collect();
                    self.record(fs, tail)
                }
            }
        };
        if ground {
            self.conv_ground.insert((m, t), v);
        } else {
            self.imp_mark[t.0 as usize] = self.imp_epoch;
            self.imp_val[t.0 as usize] = v;
        }
        v
    }

    /// Starts one use's conversion of types of module `m`'s interface: a new generation of
    /// the per-`TypeId` scratch, which holds the use's conversions (a shared subterm converted
    /// once) and, set first, its quantifiers' fresh variables. No map is built per use.
    pub(super) fn begin_import(&mut self, m: ModuleId) {
        self.imp_epoch += 1;
        let n = self.ifaces[&m].types.len();
        if self.imp_mark.len() < n {
            self.imp_mark.resize(n, 0);
            self.imp_val.resize(n, 0);
        }
    }

    /// A use of another module's value: a fresh instance of its scheme, the quantifiers'
    /// copies recorded as the use's row (in scheme order).
    pub(super) fn import_value(&mut self, e: ExprId, g: nuni_ir::GlobalRef, at: (u32, u32)) -> u32 {
        let Some(&iface) = self.ifaces.get(&g.module) else { return self.fresh(Content::Error) };
        let Some(value) = iface.values.get(g.item.index() as usize) else {
            return self.fresh(Content::Error);
        };
        if self.over_budget(at) {
            return self.fresh(Content::Error);
        }
        let quants = iface.quantifiers(value.scheme);
        let fresh: Vec<u32> = quants
            .iter()
            .map(|&q| {
                let class = match iface.types.view(q) {
                    TypeView::Var { class, .. } => class,
                    _ => None,
                };
                self.fresh(Content::Flex(class))
            })
            .collect();
        self.begin_import(g.module);
        for (&q, &f) in quants.iter().zip(&fresh) {
            self.imp_mark[q.0 as usize] = self.imp_epoch;
            self.imp_val[q.0 as usize] = f;
        }
        let subst = Subst { names: &[], vars: &[] };
        let t = self.import_type(g.module, value.scheme.ty, &subst, 0);
        if !fresh.is_empty() {
            self.inst.push((e, fresh));
        }
        t
    }

    /// Another module's constructor (a union's, or a record alias's) at a fresh instance, as
    /// [`Infer::ctor_parts`].
    pub(super) fn import_ctor_parts(
        &mut self,
        g: nuni_ir::GlobalRef,
    ) -> Option<(Vec<u32>, Vec<u32>, u32)> {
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
                        iface.types.view(unalias(&iface.types, alias.body))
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
        let vars = self.class_params(params);
        let subst = Subst { names: params, vars: &vars };
        self.begin_import(g.module);
        let args: Vec<u32> =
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

    /// Another module's alias applied to annotations: its body with the parameters replaced.
    pub(super) fn import_alias(
        &mut self,
        g: nuni_ir::GlobalRef,
        args: nuni_ir::Range,
        rigids: &mut HashMap<Symbol, u32>,
    ) -> u32 {
        let Some(&iface) = self.ifaces.get(&g.module) else { return self.fresh(Content::Error) };
        let Some(alias) = iface.aliases.get(g.item.index() as usize) else {
            return self.fresh(Content::Error);
        };
        let hir = self.hir;
        let arg_types: Vec<u32> =
            hir.extra(args).iter().map(|&a| self.annotation_type(AnnId(a), rigids)).collect();
        let subst = Subst { names: &alias.params, vars: &arg_types };
        self.begin_import(g.module);
        self.import_type(g.module, alias.body, &subst, 0)
    }
}

/// The variables of an imported type: by `TypeId` (a scheme's quantifiers) or by name (a
/// union's or alias's parameters).
pub(super) struct Subst<'s> {
    pub(super) names: &'s [Symbol],
    pub(super) vars: &'s [u32],
}

impl Subst<'_> {
    /// The variable a named parameter stands for (a quantifier's is set in the use's
    /// scratch, [`Infer::begin_import`]).
    pub(super) fn get(&self, name: Option<Symbol>) -> Option<u32> {
        let n = name?;
        self.names.iter().position(|&p| p == n).map(|i| self.vars[i])
    }
}

/// Follows aliases to the type they stand for.
fn unalias(table: &TypeTable, mut t: TypeId) -> TypeId {
    while let TypeView::Alias { actual, .. } = table.view(t) {
        t = actual;
    }
    t
}
