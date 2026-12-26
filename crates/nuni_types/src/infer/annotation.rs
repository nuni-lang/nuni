//! Annotations as types, as Elm's `compiler/src/Type/Instantiate.hs:30` (`fromSrcType`) builds
//! them: a written variable is rigid (`Type/Type.hs:309`, `nameToRigid`), and
//! one an enclosing annotation binds is that annotation's (Elm's RTV,
//! `Type/Constrain/Expression.hs:555`); an alias is expanded with its parameters replaced; an
//! extensible record over a record merges into it. Built as nodes, a variable-free annotation
//! is ground and shared.
//!
//! An annotated definition is checked as Elm's `TypedDef` (`Constrain/Expression.hs:555`): its
//! body against rigid copies (skolems) of its annotation's generic variables, which must stay
//! generic (`group`).

use super::*;

impl Infer<'_> {
    /// An annotation as a type, `depth` levels below the root annotation being converted: +1
    /// per type child and +1 per alias expanded, as inference's own recursion counts (plan
    /// E6-D7; an arrow spine is one level, walked iteratively). Past [`MAX_TYPE_DEPTH`] the
    /// rest is the poison type and the cut is flagged for the root's caller, which reports it
    /// at the root ([`Infer::report_cut`]), never at a place inside an alias.
    pub(super) fn annotation_type(
        &mut self,
        ann: AnnId,
        rigids: &mut HashMap<Symbol, Var>,
        depth: u32,
    ) -> Var {
        if depth >= MAX_TYPE_DEPTH {
            return self.cut_here();
        }
        match self.hir.anns[ann] {
            AnnKind::Var(name) => self.var_type(name, rigids),
            // A variable applied: its image applied, if an alias's parameter stands for a type
            // constructor (`type alias F f = f Int` at `F List`).
            AnnKind::VarApp { var, args } => {
                let hir = self.hir;
                let xs: Vec<Var> =
                    hir.ids(args).map(|x| self.annotation_type(x, rigids, depth + 1)).collect();
                let head = self.var_type(var, rigids);
                self.var_app(head, &xs)
            }
            // A union applied to arguments, or an alias expanded (this module's or, through
            // its interface, an imported one's).
            AnnKind::App { head, args } => {
                let g = self.hir.heads[head as usize];
                if g.item.kind() == ItemKind::Alias {
                    return self.alias_type(ann, g, args, rigids, depth);
                }
                let c = (self.tycon)(self.hir, g);
                let hir = self.hir;
                let xs: Vec<Var> =
                    hir.ids(args).map(|x| self.annotation_type(x, rigids, depth + 1)).collect();
                self.app(c, &xs)
            }
            AnnKind::Tuple(r) => {
                let hir = self.hir;
                let xs: Vec<Var> =
                    hir.ids(r).map(|x| self.annotation_type(x, rigids, depth + 1)).collect();
                let members = self.range(&xs);
                self.node(Content::Tuple(members))
            }
            // Built as nodes, so a variable-free annotation is ground (shared safely). The
            // arrows are a spine with no syntactic limit (`a -> b -> …`), walked iteratively; one
            // longer than the type-depth limit is that Limit.
            AnnKind::Arrow(..) => {
                let hir = self.hir;
                let mut args = Vec::new();
                let mut last = ann;
                while let AnnKind::Arrow(a, b) = hir.anns[last] {
                    args.push(a);
                    last = b;
                    if args.len() as u32 >= MAX_TYPE_DEPTH {
                        return self.cut_here();
                    }
                }
                let types: Vec<Var> =
                    args.iter().map(|&a| self.annotation_type(a, rigids, depth + 1)).collect();
                let mut t = self.annotation_type(last, rigids, depth + 1);
                for &a in types.iter().rev() {
                    t = self.node(Content::Fn(a, t));
                }
                t
            }
            AnnKind::Unit => self.unit_node,
            AnnKind::Record { fields, ext } => {
                let hir = self.hir;
                let fs: Vec<(Symbol, Var)> = hir
                    .pairs(fields)
                    .map(|(f, a)| (f, self.annotation_type(a, rigids, depth + 1)))
                    .collect();
                let tail = if ext == u32::MAX {
                    self.empty_record
                } else {
                    self.var_type(Symbol::from_raw(ext), rigids)
                };
                let at = self.alias_use.unwrap_or(hir.ann_span[ann]);
                self.extended(fs, tail, at)
            }
            AnnKind::Error => self.fresh(Content::Error),
        }
    }

    /// A definition's (or port's) annotation: within it, an alias applied to the same
    /// arguments twice is one node (`f : R a -> R a`: an instance's parameter and result share
    /// their row). A depth cut while converting it is reported at it. Its new variables are
    /// rigid.
    pub(super) fn header_annotation(
        &mut self,
        ann: AnnId,
        rigids: &mut HashMap<Symbol, Var>,
    ) -> Var {
        self.share_expansions = true;
        self.alias_scope.clear();
        let t = self.annotation_type(ann, rigids, 0);
        self.share_expansions = false;
        self.alias_scope.clear();
        self.report_cut(self.hir.ann_span[ann]);
        t
    }

    /// Annotation `ann` and its context, `rigids` the variables in scope (its own are added):
    /// the poison type, on no context, if it is ill-kinded (its errors reported). `var` is a
    /// class's variable and its kind, for a method's.
    pub(super) fn whole_annotation(
        &mut self,
        ann: AnnId,
        rigids: &mut HashMap<Symbol, Var>,
        var: Option<(Symbol, Kind)>,
    ) -> (Var, Vec<(GlobalRef, Var)>) {
        let input = crate::kinds::Input {
            hir: self.hir,
            ifaces: self.ifaces,
            interner: self.interner,
            file: self.file,
        };
        let kind = |v: &Var| self.rigid_kind.get(v).copied().unwrap_or(Kind::STAR);
        let scope = rigids.iter().map(|(&name, v)| (name, kind(v))).chain(var);
        let Some(kinds) = self.kinds.annotation(&input, ann, scope, &mut self.diags) else {
            return (self.fresh(Content::Error), Vec::new());
        };
        let ty = self.header_annotation(ann, rigids);
        for (name, kind) in kinds.into_iter().chain(var).filter(|k| k.1 != Kind::STAR) {
            if let Some(&v) = rigids.get(&name) {
                self.rigid_kind.insert(v, kind);
            }
        }
        (ty, self.written_context(ann, rigids))
    }

    /// The name a binder's depth cuts are reported at.
    pub(super) fn binder_span(&self, b: Binder) -> ByteRange {
        match b {
            Binder::Def(d) => self.hir.defs[d].name_span,
            Binder::Local(l) => self.hir.locals[l].1,
        }
    }

    /// An annotation variable: the one `rigids` maps its name to, or a new rigid variable.
    pub(super) fn var_type(&mut self, name: Symbol, rigids: &mut HashMap<Symbol, Var>) -> Var {
        if let Some(&v) = rigids.get(&name) {
            return v;
        }
        let v = self.fresh(Content::Rigid(name));
        rigids.insert(name, v);
        v
    }

    /// `{ ext | fields }` where `ext` is a type: a variable or the poison type extends the
    /// record, a record (an extensible alias applied to a record) is merged into it, the
    /// written fields winning (`Unify.hs:682`, `gatherFields`), and anything else is the
    /// bad-extension error, at `at`: the use of the alias that the record is in, as what is
    /// given to that is what is wrong.
    pub(super) fn extended(&mut self, fields: Vec<(Symbol, Var)>, ext: Var, at: ByteRange) -> Var {
        let e = self.find(ext);
        match self.content_of(e) {
            Content::Flex | Content::Rigid(..) | Content::Error | Content::EmptyRecord => {
                self.record(fields, e)
            }
            Content::Record(..) => {
                // Reports like every cut, though no test reaches it: an annotation's records are
                // built merged (one segment, here and in `import_type`, whose interface rows
                // are merged by `freeze` or bounded by the builder), so no row is a chain.
                let Ok((own, tail)) = self.flatten(e, 0) else {
                    return self.cut_here();
                };
                let mut all = fields;
                for &(f, x) in self.fields(own) {
                    if !all.iter().any(|&(g, _)| g == f) {
                        all.push((f, x));
                    }
                }
                self.record(all, tail)
            }
            _ => {
                self.report(codes::BAD_EXTENSION, at, messages::BAD_EXTENSION);
                self.fresh(Content::Error)
            }
        }
    }

    /// One of the module's aliases applied to `args` at `depth`: its body with the parameters
    /// replaced by the arguments' types, both a level down. A nullary alias is expanded once
    /// and shared (it is ground); a memo hit is not measured again.
    pub(super) fn alias_type(
        &mut self,
        ann: AnnId,
        g: nuni_ir::GlobalRef,
        args: nuni_ir::Range<AnnId>,
        rigids: &mut HashMap<Symbol, Var>,
        depth: u32,
    ) -> Var {
        let hir = self.hir;
        let at = hir.ann_span[ann];
        if g.module != hir.module {
            return self.import_alias(g, args, rigids, depth, at);
        }
        let idx = g.item.index();
        let Some(decl) = hir.aliases.get(idx as usize) else { return self.fresh(Content::Error) };
        let arg_types: Vec<Var> =
            hir.ids(args).map(|a| self.annotation_type(a, rigids, depth + 1)).collect();
        let key: Vec<Var> = arg_types.iter().map(|&t| self.find(t)).collect();
        if let Some(&v) = self.alias_memo.get(&(idx, key.clone())) {
            return v;
        }
        if self.share_expansions
            && let Some(&v) = self.alias_scope.get(&(idx, key.clone()))
        {
            return v;
        }
        self.work += 1;
        if self.over_budget(at) {
            return self.fresh(Content::Error);
        }
        let mut names: HashMap<Symbol, Var> =
            decl.params.iter().copied().zip(arg_types.iter().copied()).collect();
        let outer = self.alias_use.replace(at);
        let t = self.annotation_type(decl.body, &mut names, depth + 1);
        self.alias_use = outer;
        // A poisoned expansion is not shared (its uses fail independently).
        let root = self.find(t);
        if self.is_ground(root) {
            self.alias_memo.insert((idx, key), t);
        } else if self.share_expansions && !matches!(self.content_of(root), Content::Error) {
            self.alias_scope.insert((idx, key), t);
        }
        t
    }

    /// Checks the annotated definition `\params -> body` against its annotation's type, `ann`
    /// ([`Infer::check_function`]), over rigid copies of the annotation's generic variables
    /// `vars`, with their names in scope as rigid (RTV) and its `context` given while it is
    /// checked; the predicates its body needs are reduced at the end (`predicate`). Returns the
    /// skolems.
    /// The walks over `ann` cut only where generalizing it did, which reported at the binder
    /// (and poisoned `ann`): their cuts report there too.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_annotated(
        &mut self,
        binder: Binder,
        written: Option<AnnId>,
        ann: Var,
        vars: &[Var],
        context: &[Pred],
        params: nuni_ir::Range<PatId>,
        body: ExprId,
    ) -> Vec<Var> {
        let skolems: Vec<Var> = vars.iter().map(|&g| self.fresh(self.content_of(g))).collect();
        // An instance's body sees the variables its head names, not its class's methods'.
        let scoped = match binder {
            Binder::Def(d) => match self.signature.get(&d) {
                Some(&Signature::Instance(i, _)) => self.hir.instances[i as usize].vars.len(),
                _ => vars.len(),
            },
            _ => vars.len(),
        };
        self.new_instance();
        // The scope is extended in place and restored after (no copy per definition).
        let mut shadowed = Vec::new();
        for (k, (&g, &s)) in vars.iter().zip(&skolems).enumerate() {
            self.set_copy(g, s);
            self.skolems.push((s, g));
            if let Some(written) = written {
                self.annotated.insert(s, written);
            }
            if let Some(&kind) = self.rigid_kind.get(&g) {
                self.rigid_kind.insert(s, kind);
            }
            if let Content::Rigid(name) = self.content_of(g)
                && k < scoped
            {
                shadowed.push((name, self.rtv.insert(name, s)));
            }
        }
        let expected = self.instantiate(ann, 0);
        self.report_cut(self.binder_span(binder));
        self.checking.push((binder, expected));
        let given = self.givens.len();
        for p in context {
            self.givens.push((p.class, skolems[p.var as usize]));
        }
        let (mark, errors) = (self.pending.len(), self.diags.len());
        self.check_function(params, body, expected);
        let inner = self.cur_level;
        self.cur_level = inner.outer();
        let atoms = self.reduce(mark);
        self.pass_out(atoms, self.diags.len() > errors);
        self.cur_level = inner;
        self.givens.truncate(given);
        self.checking.pop();
        for (name, old) in shadowed.into_iter().rev() {
            match old {
                Some(v) => self.rtv.insert(name, v),
                None => self.rtv.remove(&name),
            };
        }
        skolems
    }
}
