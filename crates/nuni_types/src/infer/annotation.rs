//! Annotations as types: rigid variables (Elm's RTV), classes by name, extensible records,
//! aliases, and the check of an annotated body against rigid copies of its annotation.

use super::*;

impl Infer<'_> {
    /// Fresh flexible variables for a declaration's parameters, each classed by its name (a
    /// parameter named like a class keeps it, `Solve.hs` `nameToContent`).
    pub(super) fn class_params(&mut self, params: &[Symbol]) -> Vec<u32> {
        params
            .iter()
            .map(|&p| {
                let class = Class::of_name(self.interner.resolve(p));
                self.fresh(Content::Flex(class))
            })
            .collect()
    }

    pub(super) fn annotation_type(&mut self, ann: AnnId, rigids: &mut HashMap<Symbol, u32>) -> u32 {
        match self.hir.anns[ann] {
            AnnKind::Var(name) => self.var_type(name, rigids),
            // A union applied to arguments, or an alias expanded (this module's or, through
            // its interface, an imported one's).
            AnnKind::App { head, args } => {
                let g = self.hir.heads[head as usize];
                if g.item.kind() == ItemKind::Alias {
                    return self.alias_type(ann, g, args, rigids);
                }
                let c = (self.tycon)(self.hir, g);
                let hir = self.hir;
                let xs: Vec<u32> = hir
                    .extra(args)
                    .iter()
                    .map(|&x| self.annotation_type(AnnId(x), rigids))
                    .collect();
                self.app(c, &xs)
            }
            AnnKind::Tuple(r) => {
                let hir = self.hir;
                let xs: Vec<u32> =
                    hir.extra(r).iter().map(|&x| self.annotation_type(AnnId(x), rigids)).collect();
                let (start, len) = self.range(&xs);
                self.node(Content::Tuple(start, len))
            }
            // Built as nodes, so a variable-free annotation is ground (shared safely). The
            // arrows are a spine with no syntactic limit (`a -> b -> …`), walked iteratively
            // (architecture, "Spines"); one longer than the type-depth limit is that Limit.
            AnnKind::Arrow(..) => {
                let hir = self.hir;
                let mut args = Vec::new();
                let mut last = ann;
                while let AnnKind::Arrow(a, b) = hir.anns[last] {
                    args.push(a);
                    last = b;
                    if args.len() as u32 >= MAX_TYPE_DEPTH {
                        self.limit(
                            codes::TYPE_DEPTH_LIMIT,
                            hir.ann_span[ann],
                            "this type is nested more than 10,000 levels deep",
                        );
                        return self.fresh(Content::Error);
                    }
                }
                let types: Vec<u32> =
                    args.iter().map(|&a| self.annotation_type(a, rigids)).collect();
                let mut t = self.annotation_type(last, rigids);
                for &a in types.iter().rev() {
                    t = self.node(Content::Fn(a, t));
                }
                t
            }
            AnnKind::Unit => self.unit_node,
            AnnKind::Record { fields, ext } => {
                let hir = self.hir;
                let fs: Vec<(Symbol, u32)> = hir
                    .extra(fields)
                    .chunks(2)
                    .filter_map(|p| match p {
                        [f, a] => Some((Symbol::from_raw(*f), *a)),
                        _ => None,
                    })
                    .collect();
                let fs: Vec<(Symbol, u32)> = fs
                    .into_iter()
                    .map(|(f, a)| (f, self.annotation_type(AnnId(a), rigids)))
                    .collect();
                let tail = if ext == u32::MAX {
                    self.empty_record
                } else {
                    self.var_type(Symbol::from_raw(ext), rigids)
                };
                self.extended(fs, tail, hir.ann_span[ann])
            }
            AnnKind::Error => self.fresh(Content::Error),
        }
    }

    /// A definition's annotation: within it, an alias applied to the same arguments twice is
    /// one node (`f : R a -> R a`: an instance's parameter and result share their row).
    pub(super) fn header_annotation(
        &mut self,
        ann: AnnId,
        rigids: &mut HashMap<Symbol, u32>,
    ) -> u32 {
        self.share_expansions = true;
        self.alias_scope.clear();
        let t = self.annotation_type(ann, rigids);
        self.share_expansions = false;
        self.alias_scope.clear();
        t
    }

    /// An annotation variable: the one `rigids` maps its name to, or a new rigid variable.
    pub(super) fn var_type(&mut self, name: Symbol, rigids: &mut HashMap<Symbol, u32>) -> u32 {
        if let Some(&v) = rigids.get(&name) {
            return v;
        }
        let class = Class::of_name(self.interner.resolve(name));
        let v = self.fresh(Content::Rigid(name, class));
        rigids.insert(name, v);
        v
    }

    /// `{ ext | fields }` where `ext` is a type: a variable or the poison type extends the
    /// record, a record (an extensible alias applied to a record) is merged into it, the
    /// written fields winning (`gatherFields`), and anything else is the bad-extension error.
    pub(super) fn extended(&mut self, fields: Vec<(Symbol, u32)>, ext: u32, at: (u32, u32)) -> u32 {
        let e = self.find(ext);
        match self.content[e as usize] {
            Content::Flex(_) | Content::Rigid(..) | Content::Error | Content::EmptyRecord => {
                self.record(fields, e)
            }
            Content::Record(..) => {
                let Ok((start, len, tail)) = self.flatten(e, 0) else {
                    return self.fresh(Content::Error);
                };
                let mut all = fields;
                for k in start..start + len {
                    let (f, x) = self.fpool[k as usize];
                    if !all.iter().any(|&(g, _)| g == f) {
                        all.push((f, x));
                    }
                }
                self.record(all, tail)
            }
            _ => {
                self.report(
                    codes::BAD_EXTENSION,
                    at,
                    "this record is extended by a type that is not a record",
                );
                self.fresh(Content::Error)
            }
        }
    }

    /// One of the module's aliases applied to `args`: its body with the parameters replaced
    /// by the arguments' types. A nullary alias is expanded once and shared (it is ground).
    pub(super) fn alias_type(
        &mut self,
        ann: AnnId,
        g: nuni_ir::GlobalRef,
        args: nuni_ir::Range,
        rigids: &mut HashMap<Symbol, u32>,
    ) -> u32 {
        let hir = self.hir;
        if g.module != hir.module {
            return self.import_alias(g, args, rigids);
        }
        let idx = g.item.index();
        let Some(decl) = hir.aliases.get(idx as usize) else { return self.fresh(Content::Error) };
        let arg_types: Vec<u32> =
            hir.extra(args).iter().map(|&a| self.annotation_type(AnnId(a), rigids)).collect();
        let key: Vec<u32> = arg_types.iter().map(|&t| self.find(t)).collect();
        if let Some(&v) = self.alias_memo.get(&(idx, key.clone())) {
            return v;
        }
        if self.share_expansions
            && let Some(&v) = self.alias_scope.get(&(idx, key.clone()))
        {
            return v;
        }
        self.work += 1;
        if self.over_budget(hir.ann_span[ann]) {
            return self.fresh(Content::Error);
        }
        let mut names: HashMap<Symbol, u32> =
            decl.params.iter().copied().zip(arg_types.iter().copied()).collect();
        let t = self.annotation_type(decl.body, &mut names);
        // A poisoned expansion is not shared (its uses fail independently).
        let root = self.find(t);
        if self.ground[root as usize] {
            self.alias_memo.insert((idx, key), t);
        } else if self.share_expansions && !matches!(self.content[root as usize], Content::Error) {
            self.alias_scope.insert((idx, key), t);
        }
        t
    }

    /// Checks `body` (an annotated definition's type, `ann`) against rigid copies of the
    /// annotation's generic variables, with their names in scope as rigid (RTV) while it is
    /// checked. Returns the skolems.
    pub(super) fn check_annotated(
        &mut self,
        binder: Binder,
        ann: u32,
        body: impl FnOnce(&mut Self) -> u32,
        at: (u32, u32),
    ) -> Vec<u32> {
        let mut vars = Vec::new();
        self.new_walk();
        self.generic_vars(ann, &mut vars, 0);
        let skolems: Vec<u32> =
            vars.iter().map(|&g| self.fresh(self.content[g as usize])).collect();
        self.new_instance();
        // The scope is extended in place and restored after (no copy per definition).
        let mut shadowed = Vec::new();
        for (&g, &s) in vars.iter().zip(&skolems) {
            self.set_copy(g, s);
            self.skolems.push((s, g));
            if let Content::Rigid(name, _) = self.content[g as usize] {
                shadowed.push((name, self.rtv.insert(name, s)));
            }
        }
        let expected = self.instantiate(ann, 0);
        self.checking.push((binder, expected));
        let bt = body(self);
        self.checking.pop();
        self.expect(bt, expected, at);
        for (name, old) in shadowed.into_iter().rev() {
            match old {
                Some(v) => self.rtv.insert(name, v),
                None => self.rtv.remove(&name),
            };
        }
        skolems
    }
}
