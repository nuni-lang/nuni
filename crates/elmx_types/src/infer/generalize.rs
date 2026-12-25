//! Generalization and instantiation by levels (Rémy 1992; Kiselyov, "How OCaml type checker
//! works"): at the end of a group, the variables of its binders' types above the outer level
//! become generic (Elm's `compiler/src/Type/Solve.hs:276`, `generalize`, over rank pools), and
//! each use copies the generic part of its binder's type afresh, sharing the rest (`:575`,
//! `makeCopy`), its quantifiers' copies recorded as the use's instantiation row.
//!
//! A binder's generic variables are listed once, when it is generalized (`record_gen`): its
//! scheme's quantifiers and every use's row share that order. A structure with no variable
//! left becomes ground, shared by every instance instead of copied.

use super::*;

impl Infer<'_> {
    /// Generalizes binder type `v` above `outer` (a walk of its own). A cut is reported at
    /// `at`, the binder's name, and `v` becomes the poison type: nothing below the cut was
    /// generalized, so its uses would share what should be copied.
    pub(super) fn generalize_binder(&mut self, v: Var, outer: Level, at: ByteRange) {
        self.new_walk();
        self.generalize(v, outer, 0);
        if self.report_cut(at) {
            self.poison(v);
        }
    }

    /// Marks every variable above `outer` in the structure of `v` generic (a cut is flagged).
    pub(super) fn generalize(&mut self, v: Var, outer: Level, depth: u32) {
        if depth >= MAX_TYPE_DEPTH {
            self.cut = true;
            return;
        }
        let r = self.find(v);
        if self.ground[r] || self.visited(r) {
            return;
        }
        let lvl = self.level[r];
        let own = lvl == Level::GENERIC || lvl > outer;
        if own {
            self.level[r] = Level::GENERIC;
        }
        let content = self.content[r];
        // A structure (not a variable or the poison type) whose children all are ground.
        let mut all_ground = matches!(
            content,
            Content::Fn(..)
                | Content::App(..)
                | Content::Tuple(..)
                | Content::Record(..)
                | Content::Unit
                | Content::EmptyRecord
        );
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.generalize(c, outer, depth + 1);
            let cr = self.find(c);
            all_ground &= self.ground[cr];
            i += 1;
        }
        // This definition's own structure with no variable below it becomes ground: shared
        // by every instance, never copied (a private class root that adopted a ground node's
        // content, and the structure built over such roots, would otherwise be copied at
        // every use, doubling per level of `x_k = ( x_(k-1), x_(k-1) )`). Nothing outside the
        // definition reaches it but through its instances.
        if own && all_ground {
            self.ground[r] = true;
            self.level[r] = Level::TOP;
            if matches!(content, Content::Record(..)) {
                self.fields_ground[r] = true;
            }
        }
    }

    /// Marks definition `d` generalized, recording its generic variables now, and its
    /// `context`, the predicates among them on those.
    pub(super) fn def_generalized(&mut self, d: DefIndex, context: &[(GlobalRef, Var)]) {
        self.def_gen[d] = self.record_gen(self.def_var[d], self.hir.defs[d].name_span);
        self.def_context[d] = self.context_on(context, self.def_gen[d]);
        self.def_done[d] = true;
    }

    /// Marks local `l` generalized, as [`Infer::def_generalized`].
    pub(super) fn local_generalized(&mut self, l: LocalId, context: &[(GlobalRef, Var)]) {
        self.local_gen[l] = self.record_gen(self.local_var[l], self.hir.locals[l].1);
        self.local_context[l] = self.context_on(context, self.local_gen[l]);
        self.local_poly[l] = true;
    }

    /// Appends `v`'s generic variables (preorder of first occurrence) to the pool of
    /// generalized binders' variables; their range there. A cut is reported at `at`, the
    /// binder's name.
    pub(super) fn record_gen(&mut self, v: Var, at: ByteRange) -> VarRange {
        let mut vars = std::mem::take(&mut self.gen_pool);
        let start = vars.len();
        self.new_walk();
        self.generic_vars(v, &mut vars, 0);
        if self.report_cut(at) {
            self.poison(v);
        }
        let range = VarRange::between(start, vars.len());
        self.gen_pool = vars;
        range
    }

    /// The generic variables of `v`'s structure, in preorder of first occurrence. A cut is
    /// flagged for the caller, which reports it at the binder and poisons the root (the list
    /// is then incomplete). No test reaches one alone: the walk mostly follows the one
    /// [`Infer::generalize`] took, but `segments` reads a chained row without visit marks, so
    /// a row first met shallow and again deep could cut here only.
    pub(super) fn generic_vars(&mut self, v: Var, out: &mut Vec<Var>, depth: u32) {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            self.cut = true;
            return;
        }
        let r = self.find(v);
        if self.ground[r] || self.visited(r) {
            return;
        }
        // A row that repeats a field is merged first (the outer field kept, as `freeze` does),
        // so a variable only the dropped field had is not a quantifier. (Quantifier lists are
        // recorded once, at generalization, so this cannot reorder a later use's row.)
        let chained = match self.content[r] {
            Content::Record(_, ext) => {
                let e = self.find(ext);
                matches!(self.content[e], Content::Record(..))
            }
            _ => false,
        };
        if chained {
            let mut segs = Vec::new();
            if self.segments(r, &mut segs, depth).is_err() {
                self.cut = true;
                return;
            }
        }
        match self.content[r] {
            Content::Flex | Content::Rigid(..) => {
                if self.level[r] == Level::GENERIC {
                    out.push(r);
                }
            }
            other => {
                let mut i = self.first_child(r);
                while let Some(c) = self.child(other, i) {
                    self.generic_vars(c, out, depth + 1);
                    i += 1;
                }
            }
        }
    }

    /// The generic variables [`Self::record_gen`] recorded in `range`.
    pub(super) fn gen_vars(&self, range: VarRange) -> Vec<Var> {
        self.gen_pool[range.indices()].to_vec()
    }

    /// Whether `v` still reaches a variable above level `outer` (Elm's `adjustRank`: a
    /// structure is as young as its youngest part): one fixed to outer types is not generic.
    /// A cut answers "generic", flagged for the caller, which reports it instead of judging.
    pub(super) fn stays_generic(&mut self, v: Var, outer: Level, depth: u32) -> bool {
        if depth >= MAX_TYPE_DEPTH {
            self.cut = true;
            return true;
        }
        let r = self.find(v);
        // A ground type holds no variable; a node already visited reached none (else the walk
        // had stopped): with visit marks the walk is linear in a shared (DAG) type.
        if self.ground[r] || self.visited(r) {
            return false;
        }
        self.work += 1;
        match self.content[r] {
            Content::Flex => self.level[r] > outer,
            Content::Error => true,
            Content::Rigid(..) => false,
            // Skipping a record's ground fields changes no answer and no `work`: a ground
            // child returns before it is counted, and the extension, at the same depth, cuts
            // wherever a field would.
            c => {
                let mut i = self.first_child(r);
                while let Some(x) = self.child(c, i) {
                    if self.stays_generic(x, outer, depth + 1) {
                        return true;
                    }
                    i += 1;
                }
                false
            }
        }
    }

    /// A use `e` of generalized local `l`: instantiates the generic variables recorded at its
    /// generalization (its `local_quant`).
    pub(super) fn use_local(&mut self, e: ExprId, l: LocalId) -> Var {
        let vars = self.gen_vars(self.local_gen[l]);
        let context = self.local_context[l].clone();
        self.instance(e, self.local_var[l], &vars, &context)
    }

    /// A use `e` of the module's method `k`: an instance of its scheme.
    pub(super) fn method_use(&mut self, e: ExprId, k: u32) -> Var {
        if self.over_budget(self.hir.expr_span[e]) {
            return self.fresh(Content::Error);
        }
        let k = k as usize;
        let vars = self.gen_vars(self.method_gen[k]);
        let context = self.method_context[k].clone();
        self.instance(e, self.method_var[k], &vars, &context)
    }

    /// The rigid type of `b` while its own annotated body is checked: a use there has no
    /// row (recheck: the scheme's type itself).
    pub(super) fn own_type(&self, b: Binder) -> Option<Var> {
        self.checking.iter().rev().find(|&&(c, _)| c == b).map(|&(_, t)| t)
    }

    /// A fresh instance of `v` with `vars` (its generic variables) copied, recorded as `e`'s
    /// row, and `context` (over `vars`) needed of the copies.
    pub(super) fn instance(&mut self, e: ExprId, v: Var, vars: &[Var], context: &[Pred]) -> Var {
        self.instance_at(Some(e), v, vars, context, self.hir.expr_span[e])
    }

    /// [`Infer::instance`], with no row when `e` is `None` (an effect manager's check); a cut
    /// is reported at `at`.
    pub(super) fn instance_at(
        &mut self,
        e: Option<ExprId>,
        v: Var,
        vars: &[Var],
        context: &[Pred],
        at: ByteRange,
    ) -> Var {
        let fresh: Vec<Var> = vars
            .iter()
            .map(|&g| match self.content[g] {
                Content::Rigid(_) | Content::Flex => self.flex(),
                other => self.fresh(other),
            })
            .collect();
        self.need_all(context, &fresh, at);
        let t = self.copy_with(v, vars, &fresh);
        // A use of a binder with no quantifiers has no row (the contract).
        if let Some(e) = e
            && !fresh.is_empty()
        {
            self.inst.push((e, fresh));
        }
        self.report_cut(at);
        t
    }

    /// A copy of `v` with each of `vars` (its generic variables) replaced by its `images`.
    pub(super) fn copy_with(&mut self, v: Var, vars: &[Var], images: &[Var]) -> Var {
        self.new_instance();
        for (&g, &f) in vars.iter().zip(images) {
            self.set_copy(g, f);
        }
        self.instantiate(v, 0)
    }

    /// Copies `v` with its generic variables replaced by their copies in the current
    /// instantiation (see [`Infer::new_instance`]). Every copied node is recorded as a copy
    /// too, so a shared subterm is copied once and sharing is preserved. A cut is the poison
    /// type, flagged for the caller holding a span. No test reaches one: only generic nodes
    /// are copied, and they are what [`Infer::generalize`] reached from the same root within
    /// the depth (its cut, reported, poisoned the root).
    ///
    /// Its per-`Content` rebuild stays a copy of `freeze`'s and `import_type`'s: one shared
    /// rebuild (each node's children mapped through a `Shape`) cost w3-chain-16000 +1.45%
    /// instructions even inlined (+4.42% not), past plan E6-D6's 1% (E6 CP4, `perf-log.md`).
    pub(super) fn instantiate(&mut self, v: Var, depth: u32) -> Var {
        if depth >= MAX_TYPE_DEPTH {
            return self.cut_here();
        }
        let r = self.find(v);
        if let Some(fresh) = self.copy_of(r) {
            return fresh;
        }
        // Non-generic structure is shared, not copied.
        if self.level[r] != Level::GENERIC {
            return r;
        }
        self.work += 1;
        let copy = match self.content[r] {
            Content::Fn(a, b) => {
                let a = self.instantiate(a, depth + 1);
                let b = self.instantiate(b, depth + 1);
                self.fresh(Content::Fn(a, b))
            }
            Content::App(c, args) => {
                let xs: Vec<Var> = self
                    .members(args)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let args = self.range(&xs);
                self.fresh(Content::App(c, args))
            }
            Content::Tuple(members) => {
                let xs: Vec<Var> = self
                    .members(members)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let members = self.range(&xs);
                self.fresh(Content::Tuple(members))
            }
            // The variable's copy may be an application (an instance's head): applied, it is
            // that application extended.
            Content::VarApp(f, args) => {
                let xs: Vec<Var> = self
                    .members(args)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let f = self.instantiate(f, depth + 1);
                self.var_app(f, &xs)
            }
            // Ground fields are shared, so their range is reused (no copy per use).
            Content::Record(fields, ext) if self.fields_ground[r] => {
                let ext = self.instantiate(ext, depth + 1);
                let v = self.fresh(Content::Record(fields, ext));
                self.fields_ground[v] = true;
                v
            }
            Content::Record(fields, ext) => {
                let fields: Vec<(Symbol, Var)> = fields
                    .indices()
                    .map(|k| {
                        let (f, x) = self.fpool[k];
                        (f, self.instantiate(x, depth + 1))
                    })
                    .collect();
                let ext = self.instantiate(ext, depth + 1);
                let fields = FieldRange::append(&mut self.fpool, &fields);
                self.fresh(Content::Record(fields, ext))
            }
            other => self.fresh(other),
        };
        self.set_copy(r, copy);
        copy
    }
}
