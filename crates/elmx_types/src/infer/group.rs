//! Definition groups, top level and `let`, each one level deeper than its surroundings, in
//! Elm's order (`compiler/src/Type/Constrain/Expression.hs:607`, `recDefsHelp`): annotated
//! members bound from their annotations and generalized first, the unannotated ones solved
//! and generalized next, the annotated bodies checked last against rigid copies, each of
//! which must stay generic (`Type/Solve.hs:189`). Before every group, the values no definition
//! declares are bound: ports and an effect manager's `command`/`subscription`
//! (`Constrain/Module.hs:71`, `letPort`; `:91`, `letCmd`; `:100`, `letSub`); after every
//! group, the manager's functions are checked against Elm's shapes (`:109`,
//! `constrainEffects`; `:172`, `checkMap`).
//!
//! The predicates the unannotated members' bodies need are reduced when those members are
//! generalized, and each annotated body's at its end (`predicate`).

use predicate::Signed;

use super::*;

impl Infer<'_> {
    /// One group of mutually dependent `let` definitions (Elm's `Let`/`LetRec`): binders
    /// first (annotated ones from their annotations, generalized at once; the others
    /// monomorphic within the group), then bodies, then generalization at the `let`'s level.
    /// A destructuring generalizes each local it binds on its own (`constrainDestruct`,
    /// `Constrain/Expression.hs:511`).
    pub(super) fn let_group(&mut self, group: Range<LetDefId>) {
        let hir = self.hir;
        let outer = self.cur_level;
        self.cur_level = outer.inner();
        let defs: Vec<LetDef> = hir.ids(group).map(|d| hir.let_defs[d]).collect();
        // Per definition: its type variable.
        let mut vars = Vec::with_capacity(defs.len());
        for def in &defs {
            let v = match (def.pattern, def.local, def.annotation) {
                (Some(p), _, _) => self.pattern(p),
                (None, Some(l), Some(ann)) => {
                    // Names an enclosing annotation binds are its rigid variables (RTV).
                    // (Borrowed for the annotation; its new names are removed again after.)
                    let mut rigids = std::mem::take(&mut self.rtv);
                    let enclosing: Vec<Symbol> = rigids.keys().copied().collect();
                    let (t, context) = self.whole_annotation(ann, &mut rigids, None);
                    self.generalize_binder(t, outer, hir.locals[l].1);
                    if rigids.len() != enclosing.len() {
                        rigids.retain(|name, _| enclosing.contains(name));
                    }
                    self.rtv = rigids;
                    self.local_var[l] = t;
                    self.local_generalized(l, &context);
                    t
                }
                (None, Some(l), None) => {
                    let v = self.flex();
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
        let (mark, errors) = (self.pending.len(), self.diags.len());
        for (def, &v) in defs.iter().zip(&vars) {
            if def.pattern.is_some() {
                let bv = self.expr(def.body);
                self.expect(bv, v, hir.expr_span[def.body], Place::Taken);
            } else if !annotated(def) {
                let bv = self.function_type(def.params, def.body);
                self.expect(bv, v, at_of(def), Place::Other);
            }
        }
        self.cur_level = outer;
        let atoms = self.reduce(mark);
        if defs.iter().any(|d| d.pattern.is_some()) {
            self.restrict(&atoms);
        }
        let on: Vec<(GlobalRef, Var)> = atoms.iter().map(|a| (a.class, a.var)).collect();
        let mut bound = Vec::new();
        for (def, &v) in defs.iter().zip(&vars) {
            if annotated(def) {
                continue;
            }
            self.generalize_binder(v, outer, at_of(def));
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
                    if lv != Var::NONE {
                        self.generalize_binder(lv, outer, hir.locals[l].1);
                    }
                }
            }
            for &l in &bound {
                self.local_generalized(l, &on);
            }
        }
        self.pass_out(atoms, self.diags.len() > errors);
        self.cur_level = outer.inner();
        for (def, &v) in defs.iter().zip(&vars) {
            if !annotated(def) {
                continue;
            }
            let at = at_of(def);
            let l = def.local.expect("annotated");
            let vars = self.gen_vars(self.local_gen[l]);
            let context = self.local_context[l].clone();
            let skolems = self.check_annotated(
                Binder::Local(l),
                def.annotation,
                v,
                &vars,
                &context,
                def.params,
                def.body,
            );
            // A skolem now standing for a type from outside the definition (its level fell to
            // the enclosing one's): the annotation is more general than the definition. Nothing
            // checked later can reach these skolems (Elm: `isGeneric` after each body).
            for s in skolems {
                let r = self.find(s);
                if self.level_of(r) <= outer && matches!(self.content_of(r), Content::Rigid(..)) {
                    let msg = messages::ESCAPED_TYPE_VARIABLE;
                    self.report(codes::ESCAPED_TYPE_VARIABLE, at, msg);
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
            self.cur_level = Level::TOP.inner();
            let t = match o.kind {
                elmx_ir::OtherValueKind::Port => match o.annotation {
                    Some(a) => self.header_annotation(a, &mut HashMap::default()),
                    None => self.fresh(Content::Error),
                },
                elmx_ir::OtherValueKind::Effect => {
                    let command = self.interner.resolve(o.name) == "command";
                    let (union, out) = if command {
                        (hir.effect_cmd, TyCon::CMD)
                    } else {
                        (hir.effect_sub, TyCon::SUB)
                    };
                    match union {
                        Some(u) => {
                            let msg = self.flex();
                            let mine = self.effect_union(u, msg);
                            let theirs = self.app(out, &[msg]);
                            self.node(Content::Fn(mine, theirs))
                        }
                        None => self.fresh(Content::Error),
                    }
                }
            };
            self.cur_level = Level::TOP;
            self.generalize_binder(t, Level::TOP, o.name_span);
            let range = self.record_gen(t, o.name_span);
            self.other_gen.push(range);
            self.other_var.push(t);
        }
    }

    /// The module's effect union `u` applied to `arg`.
    pub(super) fn effect_union(&mut self, u: u32, arg: Var) -> Var {
        let g = elmx_ir::GlobalRef {
            module: self.hir.module,
            item: elmx_ir::ItemRef::new(ItemKind::Union, u),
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
        self.cur_level = Level::TOP.inner();
        let find = |inf: &Self, name: &str| {
            hir.defs
                .iter_enumerated()
                .find(|(_, d)| inf.interner.resolve(d.name) == name)
                .map(|(i, _)| i)
        };
        let mut f = || self.flex();
        let (s0, s1, s2, m1, m2, sm1, sm2) = (f(), f(), f(), f(), f(), f(), f());
        let never = self.app(TyCon::NEVER, &[]);
        let task = |inf: &mut Self, x: Var| inf.app(TyCon::TASK, &[never, x]);
        let arrows = |inf: &mut Self, ts: &[Var]| {
            let mut t = *ts.last().expect("a result");
            for &a in ts[..ts.len() - 1].iter().rev() {
                t = inf.node(Content::Fn(a, t));
            }
            t
        };
        let list_of = |inf: &mut Self, u: u32, msg: Var| {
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
        let check = |inf: &mut Self, name: &str, want: Var| -> Option<ByteRange> {
            let d = find(inf, name)?;
            let vars = inf.gen_vars(inf.def_gen[d]);
            let at = hir.defs[d].name_span;
            let have = inf.instance_at(None, inf.def_var[d], &vars, &[], at);
            inf.expect(have, want, at, Place::Other);
            Some(at)
        };
        check(self, "init", init);
        let r1 = check(self, "onEffects", on_effects);
        let r2 = check(self, "onSelfMsg", on_self);
        if let Some(at) = r1 {
            self.expect(s0, s1, at, Place::Other);
        }
        if let Some(at) = r2 {
            self.expect(s0, s2, at, Place::Other);
            self.expect(sm1, sm2, at, Place::Other);
        }
        // Elm's `checkMap`: `a` and `b` are flexible, one level deeper, and must stay generic
        // after the map is used at `(a -> b) -> M a -> M b` (they may meet each other: a map
        // `(a -> a) -> M a -> M a` passes); one fixed to an outer type is a Types error, where
        // Elm crashes (`Type/Solve.hs` `isGeneric`).
        for (u, name) in [(cmd, "cmdMap"), (sub, "subMap")] {
            if let Some(u) = u {
                self.cur_level = Level::TOP.inner().inner();
                let (a, b) = (self.flex(), self.flex());
                let ab = self.node(Content::Fn(a, b));
                let ua = self.effect_union(u, a);
                let ub = self.effect_union(u, b);
                let want = arrows(self, &[ab, ua, ub]);
                let before = self.diags.len();
                if let Some(at) = check(self, name, want)
                    && self.diags.len() == before
                {
                    let generic = |inf: &mut Self, v: Var| {
                        inf.new_walk();
                        inf.stays_generic(v, Level::TOP.inner(), 0)
                    };
                    let both = generic(self, a) && generic(self, b);
                    // A cut answers nothing: it is the `Limit`, not a judgement of the map.
                    if !self.report_cut(at) && !both {
                        let msg = messages::EFFECT_MAP_NOT_POLYMORPHIC;
                        self.report(codes::EFFECT_MAP_NOT_POLYMORPHIC, at, msg);
                    }
                }
                self.cur_level = Level::TOP.inner();
            }
        }
        self.cur_level = Level::TOP;
    }

    /// One group of mutually dependent top-level definitions (an SCC, in dependency order).
    pub(super) fn group(&mut self, group: &[DefIndex]) {
        let outer = self.cur_level;
        self.cur_level = outer.inner();
        // Annotated members, and methods' definitions: their schemes come from the annotations
        // (or the class), generalized first.
        let mut rigid_of: HashMap<DefIndex, Signed> = HashMap::default();
        for &d in group {
            let written = self.hir.defs[d].annotation.map(Signature::Annotation);
            if let Some(signature) = self.signature.get(&d).copied().or(written) {
                rigid_of.insert(d, self.signed(signature));
            } else {
                self.def_var[d] = self.flex();
            }
        }
        // Annotated definitions are usable polymorphically while the group is checked.
        // In the group's order, so a cut's place does not depend on the map's.
        for &d in group {
            if let Some(s) = rigid_of.get(&d) {
                self.generalize_binder(s.ty, outer, self.hir.defs[d].name_span);
                self.def_var[d] = s.ty;
                self.def_generalized(d, &s.context);
                if let Some(order) = &s.order {
                    let vars = self.generic_roots(order);
                    self.def_context[d] = self.positions(&s.context, &vars);
                    self.def_gen[d] = VarRange::append(&mut self.gen_pool, &vars);
                }
            }
        }
        // Elm's order (`recDefsHelp`): the unannotated members are solved and generalized
        // first, so the annotated bodies, checked last, see them polymorphically.
        let flexible = |d: DefIndex| !rigid_of.contains_key(&d);
        let (mark, errors) = (self.pending.len(), self.diags.len());
        for &d in group {
            if flexible(d) {
                let def = self.hir.defs[d];
                let body = self.function_type(def.params, def.body);
                let dv = self.def_var[d];
                self.expect(body, dv, def.name_span, Place::Other);
            }
        }
        self.cur_level = outer;
        let atoms = self.reduce(mark);
        let on: Vec<(GlobalRef, Var)> = atoms.iter().map(|a| (a.class, a.var)).collect();
        for &d in group {
            if flexible(d) {
                let dv = self.def_var[d];
                self.generalize_binder(dv, outer, self.hir.defs[d].name_span);
                self.def_generalized(d, &on);
            }
        }
        self.pass_out(atoms, self.diags.len() > errors);
        // Each annotated body against a rigid (non-generic) copy of its annotation.
        self.cur_level = outer.inner();
        for &d in group {
            if let Some(s) = rigid_of.get(&d) {
                let def = self.hir.defs[d];
                let vars = self.gen_vars(self.def_gen[d]);
                let context = self.def_context[d].clone();
                self.check_annotated(
                    Binder::Def(d),
                    def.annotation,
                    s.ty,
                    &vars,
                    &context,
                    def.params,
                    def.body,
                );
            }
        }
        self.cur_level = outer;
    }
}
