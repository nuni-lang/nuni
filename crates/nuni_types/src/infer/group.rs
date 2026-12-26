//! Definition groups, top level and `let`, each one level deeper than its surroundings, in
//! Elm's order (`compiler/src/Type/Constrain/Expression.hs:607`, `recDefsHelp`): annotated
//! members bound from their annotations and generalized first, the unannotated ones solved
//! and generalized next, the annotated bodies checked last against rigid copies, each of
//! which must stay generic (`Type/Solve.hs:189`).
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
