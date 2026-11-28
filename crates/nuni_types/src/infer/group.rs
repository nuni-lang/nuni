//! Definition groups, top level and `let`, in Elm's order (`recDefsHelp`): unannotated
//! members solved and generalized first, annotated bodies checked last; ports and effect
//! managers' values.

use super::*;

impl Infer<'_> {
    /// One group of mutually dependent `let` definitions (Elm's `Let`/`LetRec`): binders
    /// first (annotated ones from their annotations, generalized at once; the others
    /// monomorphic within the group), then bodies, then generalization at the `let`'s level.
    /// A destructuring generalizes each local it binds on its own (`constrainDestruct`).
    pub(super) fn let_group(&mut self, group: &[u32]) {
        let hir = self.hir;
        let outer = self.cur_level;
        self.cur_level = outer + 1;
        let defs: Vec<LetDef> = group.iter().map(|&d| hir.let_defs[LetDefId(d)]).collect();
        // Per definition: its type variable.
        let mut vars = Vec::with_capacity(defs.len());
        for def in &defs {
            let v = match (def.pattern, def.local, def.annotation) {
                (Some(p), _, _) => self.pattern(p),
                (None, Some(l), Some(ann)) => {
                    // Names an enclosing annotation binds are its rigid variables (RTV).
                    // (Borrowed for the annotation; its new names are removed again after.)
                    let mut rigids = std::mem::take(&mut self.rtv);
                    let before = rigids.len();
                    let t = self.header_annotation(ann, &mut rigids);
                    self.new_walk();
                    self.generalize(t, outer, 0);
                    if rigids.len() != before {
                        let mut fresh = Vec::new();
                        self.new_walk();
                        self.generic_vars(t, &mut fresh, 0);
                        for g in fresh {
                            if let Content::Rigid(name, _) = self.content[g as usize] {
                                rigids.remove(&name);
                            }
                        }
                    }
                    self.rtv = rigids;
                    self.local_var[l] = t;
                    self.generalized(l);
                    t
                }
                (None, Some(l), None) => {
                    let v = self.fresh(Content::Flex(None));
                    self.local_var[l] = v;
                    v
                }
                (None, None, _) => self.fresh(Content::Error),
            };
            vars.push(v);
        }
        let at_of = |def: &LetDef| match (def.local, def.pattern) {
            (Some(l), _) => hir.locals[l].1,
            (None, Some(p)) => hir.pat_span[p],
            (None, None) => hir.expr_span[def.body],
        };
        let annotated = |def: &LetDef| def.annotation.is_some() && def.local.is_some();
        // Elm's order (`recDefsHelp`): unannotated definitions and destructurings are solved
        // and generalized first; the annotated bodies, checked last, see them polymorphically.
        for (def, &v) in defs.iter().zip(&vars) {
            if def.pattern.is_some() {
                let bv = self.expr(def.body);
                self.expect(bv, v, hir.expr_span[def.body]);
            } else if !annotated(def) {
                let bv = self.function_type(def.params, def.body);
                self.expect(bv, v, at_of(def));
            }
        }
        self.cur_level = outer;
        let mut bound = Vec::new();
        for (def, &v) in defs.iter().zip(&vars) {
            if annotated(def) {
                continue;
            }
            self.new_walk();
            self.generalize(v, outer, 0);
            bound.clear();
            match (def.pattern, def.local) {
                (Some(p), _) => self.pattern_locals(p, &mut bound),
                (None, Some(l)) => bound.push(l),
                (None, None) => {}
            }
            // A destructured local's type need not be reachable from the pattern's (a
            // constructor's argument is not part of its union's type): each is generalized
            // too, so no node of it is left below a generic variable.
            if def.pattern.is_some() {
                for &l in &bound {
                    let lv = self.local_var[l];
                    if lv != NONE {
                        self.new_walk();
                        self.generalize(lv, outer, 0);
                    }
                }
            }
            for &l in &bound {
                self.generalized(l);
            }
        }
        self.cur_level = outer + 1;
        for (def, &v) in defs.iter().zip(&vars) {
            if !annotated(def) {
                continue;
            }
            let at = at_of(def);
            let skolems = self.check_annotated(
                Binder::Local(def.local.expect("annotated")),
                v,
                |inf| inf.function_type(def.params, def.body),
                at,
            );
            // A skolem now standing for a type from outside the definition (its level fell to
            // the enclosing one's): the annotation is more general than the definition. Nothing
            // checked later can reach these skolems (Elm: `isGeneric` after each body).
            for s in skolems {
                let r = self.find(s);
                if self.level[r as usize] <= outer
                    && matches!(self.content[r as usize], Content::Rigid(..))
                {
                    self.report(
                        codes::ESCAPED_TYPE_VARIABLE,
                        at,
                        "this annotation's type variable stands for a type from outside \
                         the definition, so the definition is less general than its annotation",
                    );
                    break;
                }
            }
        }
        self.cur_level = outer;
    }

    /// Ports and an effect manager's generated values: bound around every definition, each
    /// generalized over its variables (`Constrain/Module.hs` `letPort`, `letCmd`, `letSub`).
    pub(super) fn other_values(&mut self) {
        let hir = self.hir;
        for o in &hir.other_values {
            self.cur_level = 1;
            let t = match o.kind {
                nuni_ir::OtherValueKind::Port => match o.annotation {
                    Some(a) => self.header_annotation(a, &mut HashMap::default()),
                    None => self.fresh(Content::Error),
                },
                nuni_ir::OtherValueKind::Effect => {
                    let command = self.interner.resolve(o.name) == "command";
                    let (union, out) = if command {
                        (hir.effect_cmd, TyCon::CMD)
                    } else {
                        (hir.effect_sub, TyCon::SUB)
                    };
                    match union {
                        Some(u) => {
                            let msg = self.fresh(Content::Flex(None));
                            let mine = self.effect_union(u, msg);
                            let theirs = self.app(out, &[msg]);
                            self.node(Content::Fn(mine, theirs))
                        }
                        None => self.fresh(Content::Error),
                    }
                }
            };
            self.cur_level = 0;
            self.new_walk();
            self.generalize(t, 0, 0);
            let range = self.record_gen(t);
            self.other_gen.push(range);
            self.other_var.push(t);
        }
    }

    /// The module's effect union `u` applied to `arg`.
    pub(super) fn effect_union(&mut self, u: u32, arg: u32) -> u32 {
        let g = nuni_ir::GlobalRef {
            module: self.hir.module,
            item: nuni_ir::ItemRef::new(ItemKind::Union, u),
        };
        let con = (self.tycon)(self.hir, g);
        self.app(con, &[arg])
    }

    /// An effect manager's functions against Elm's shapes, after every definition
    /// (`constrainEffects`, `checkMap`): each is used at a fresh instance.
    pub(super) fn effect_checks(&mut self) {
        let hir = self.hir;
        let (cmd, sub) = (hir.effect_cmd, hir.effect_sub);
        if cmd.is_none() && sub.is_none() {
            return;
        }
        self.cur_level = 1;
        let find = |inf: &Self, name: &str| {
            hir.defs
                .iter_enumerated()
                .find(|(_, d)| inf.interner.resolve(d.name) == name)
                .map(|(i, _)| i)
        };
        let mut f = || self.fresh(Content::Flex(None));
        let (s0, s1, s2, m1, m2, sm1, sm2) = (f(), f(), f(), f(), f(), f(), f());
        let never = self.app(TyCon::NEVER, &[]);
        let task = |inf: &mut Self, x: u32| inf.app(TyCon::TASK, &[never, x]);
        let arrows = |inf: &mut Self, ts: &[u32]| {
            let mut t = *ts.last().expect("a result");
            for &a in ts[..ts.len() - 1].iter().rev() {
                t = inf.node(Content::Fn(a, t));
            }
            t
        };
        let list_of = |inf: &mut Self, u: u32, msg: u32| {
            let e = inf.effect_union(u, msg);
            inf.app(TyCon::LIST, &[e])
        };
        let init = task(self, s0);
        let router1 = self.app(TyCon::ROUTER, &[m1, sm1]);
        let mut on_effects = vec![router1];
        for u in [cmd, sub].into_iter().flatten() {
            let l = list_of(self, u, m1);
            on_effects.push(l);
        }
        let t1 = task(self, s1);
        on_effects.extend([s1, t1]);
        let on_effects = arrows(self, &on_effects);
        let router2 = self.app(TyCon::ROUTER, &[m2, sm2]);
        let t2 = task(self, s2);
        let on_self = arrows(self, &[router2, sm2, s2, t2]);
        let check = |inf: &mut Self, name: &str, want: u32| -> Option<(u32, u32)> {
            let d = find(inf, name)?;
            let vars = inf.gen_vars(inf.def_gen[d]);
            let have = inf.instance_at(None, inf.def_var[d], &vars);
            let at = hir.defs[d].name_span;
            inf.expect(have, want, at);
            Some(at)
        };
        check(self, "init", init);
        let r1 = check(self, "onEffects", on_effects);
        let r2 = check(self, "onSelfMsg", on_self);
        if let Some(at) = r1 {
            self.expect(s0, s1, at);
        }
        if let Some(at) = r2 {
            self.expect(s0, s2, at);
            self.expect(sm1, sm2, at);
        }
        // Elm's `checkMap`: `a` and `b` are flexible, one level deeper, and must stay generic
        // after the map is used at `(a -> b) -> M a -> M b` (they may meet each other: a map
        // `(a -> a) -> M a -> M a` passes); one fixed to an outer type is a Types error, where
        // Elm crashes (`Type/Solve.hs` `isGeneric`).
        for (u, name) in [(cmd, "cmdMap"), (sub, "subMap")] {
            if let Some(u) = u {
                self.cur_level = 2;
                let (a, b) = (self.fresh(Content::Flex(None)), self.fresh(Content::Flex(None)));
                let ab = self.node(Content::Fn(a, b));
                let ua = self.effect_union(u, a);
                let ub = self.effect_union(u, b);
                let want = arrows(self, &[ab, ua, ub]);
                let before = self.diags.len();
                if let Some(at) = check(self, name, want)
                    && self.diags.len() == before
                    && !({
                        self.new_walk();
                        self.stays_generic(a, 1, 0)
                    } && {
                        self.new_walk();
                        self.stays_generic(b, 1, 0)
                    })
                {
                    self.report(
                        codes::EFFECT_MAP_NOT_POLYMORPHIC,
                        at,
                        "this map must work for any types `a` and `b`",
                    );
                }
                self.cur_level = 1;
            }
        }
        self.cur_level = 0;
    }

    pub(super) fn group(&mut self, group: &[DefIndex]) {
        let outer = self.cur_level;
        self.cur_level = outer + 1;
        // Annotated members: their schemes come from the annotations, generalized first.
        let mut rigid_of: HashMap<DefIndex, u32> = HashMap::default();
        for &d in group {
            if let Some(ann) = self.hir.defs[d].annotation {
                let mut rigids = HashMap::default();
                let t = self.header_annotation(ann, &mut rigids);
                rigid_of.insert(d, t);
            } else {
                self.def_var[d] = self.fresh(Content::Flex(None));
            }
        }
        // Annotated definitions are usable polymorphically while the group is checked.
        for (&d, &t) in &rigid_of {
            self.new_walk();
            self.generalize(t, outer, 0);
            self.def_var[d] = t;
            self.def_generalized(d);
        }
        // Elm's order (`recDefsHelp`): the unannotated members are solved and generalized
        // first, so the annotated bodies, checked last, see them polymorphically.
        let flexible = |d: DefIndex| !rigid_of.contains_key(&d);
        for &d in group {
            if flexible(d) {
                let at = self.hir.defs[d].name_span;
                let body = self.def_body(d);
                let dv = self.def_var[d];
                self.expect(body, dv, at);
            }
        }
        self.cur_level = outer;
        for &d in group {
            if flexible(d) {
                let dv = self.def_var[d];
                self.new_walk();
                self.generalize(dv, outer, 0);
                self.def_generalized(d);
            }
        }
        // Each annotated body against a rigid (non-generic) copy of its annotation.
        self.cur_level = outer + 1;
        for &d in group {
            if let Some(&ann) = rigid_of.get(&d) {
                let at = self.hir.defs[d].name_span;
                self.check_annotated(Binder::Def(d), ann, |inf| inf.def_body(d), at);
            }
        }
        self.cur_level = outer;
    }
}
