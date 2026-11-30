//! Generalization and instantiation by levels (Rémy 1992; Kiselyov, "How OCaml type checker
//! works"): variables above the outer level become generic at the end of a group, and each
//! use copies a scheme's generic variables afresh, recording its instantiation row.

use super::*;

impl Infer<'_> {
    /// Whether `v` still reaches a variable above level `outer` (Elm's `adjustRank`: a
    /// structure is as young as its youngest part): one fixed to outer types is not generic.
    pub(super) fn stays_generic(&mut self, v: u32, outer: u32, depth: u32) -> bool {
        if depth >= MAX_TYPE_DEPTH {
            return true;
        }
        let r = self.find(v);
        // A ground type holds no variable; a node already visited reached none (else the walk
        // had stopped): with visit marks the walk is linear in a shared (DAG) type.
        if self.ground[r as usize] || self.visited(r) {
            return false;
        }
        self.work += 1;
        match self.content[r as usize] {
            Content::Flex(_) => self.level[r as usize] > outer,
            Content::Error => true,
            Content::Rigid(..) => false,
            c => {
                let mut i = 0;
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

    /// Marks every variable above `outer` in the structure of `v` generic.
    pub(super) fn generalize(&mut self, v: u32, outer: u32, depth: u32) {
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.ground[r as usize] || self.visited(r) {
            return;
        }
        let lvl = self.level[r as usize];
        let own = lvl == GENERIC || lvl > outer;
        if own {
            self.level[r as usize] = GENERIC;
        }
        let content = self.content[r as usize];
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
            all_ground &= self.ground[cr as usize];
            i += 1;
        }
        // This definition's own structure with no variable below it becomes ground: shared
        // by every instance, never copied (a private class root that adopted a ground node's
        // content, and the structure built over such roots, would otherwise be copied at
        // every use, doubling per level of `x_k = ( x_(k-1), x_(k-1) )`). Nothing outside the
        // definition reaches it but through its instances.
        if own && all_ground {
            self.ground[r as usize] = true;
            self.level[r as usize] = 0;
            if matches!(content, Content::Record(..)) {
                self.fields_ground[r as usize] = true;
            }
        }
    }

    /// The generic variables of `v`'s structure, in preorder of first occurrence.
    pub(super) fn generic_vars(&mut self, v: u32, out: &mut Vec<u32>, depth: u32) {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.ground[r as usize] || self.visited(r) {
            return;
        }
        // A row that repeats a field is merged first (the outer field kept, as `freeze` does),
        // so a variable only the dropped field had is not a quantifier. (Quantifier lists are
        // recorded once, at generalization, so this cannot reorder a later use's row.)
        let chained = match self.content[r as usize] {
            Content::Record(_, _, ext) => {
                let e = self.find(ext);
                matches!(self.content[e as usize], Content::Record(..))
            }
            _ => false,
        };
        if chained {
            let mut segs = Vec::new();
            if self.segments(r, &mut segs, depth).is_err() {
                return;
            }
        }
        match self.content[r as usize] {
            Content::Flex(_) | Content::Rigid(..) => {
                if self.level[r as usize] == GENERIC {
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

    /// Copies `v` with its generic variables replaced by their copies in the current
    /// instantiation (see [`Infer::new_instance`]). Every copied node is recorded as a copy
    /// too, so a shared subterm is copied once and sharing is preserved.
    pub(super) fn instantiate(&mut self, v: u32, depth: u32) -> u32 {
        if depth >= MAX_TYPE_DEPTH {
            return self.fresh(Content::Error);
        }
        let r = self.find(v);
        if let Some(fresh) = self.copy_of(r) {
            return fresh;
        }
        // Non-generic structure is shared, not copied.
        if self.level[r as usize] != GENERIC {
            return r;
        }
        self.work += 1;
        let copy = match self.content[r as usize] {
            Content::Fn(a, b) => {
                let a = self.instantiate(a, depth + 1);
                let b = self.instantiate(b, depth + 1);
                self.fresh(Content::Fn(a, b))
            }
            Content::App(c, start, len) => {
                let xs: Vec<u32> = self
                    .members(start, len)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::App(c, start, len))
            }
            Content::Tuple(start, len) => {
                let xs: Vec<u32> = self
                    .members(start, len)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            // Ground fields are shared, so their range is reused (no copy per use).
            Content::Record(start, len, ext) if self.fields_ground[r as usize] => {
                let ext = self.instantiate(ext, depth + 1);
                let v = self.fresh(Content::Record(start, len, ext));
                self.fields_ground[v as usize] = true;
                v
            }
            Content::Record(start, len, ext) => {
                let fields: Vec<(Symbol, u32)> = (start..start + len)
                    .map(|k| {
                        let (f, x) = self.fpool[k as usize];
                        (f, self.instantiate(x, depth + 1))
                    })
                    .collect();
                let ext = self.instantiate(ext, depth + 1);
                let start = self.fpool.len() as u32;
                self.fpool.extend(fields);
                self.fresh(Content::Record(start, len, ext))
            }
            other => self.fresh(other),
        };
        self.set_copy(r, copy);
        copy
    }

    /// A use `e` of generalized local `l`: instantiates the generic variables recorded at its
    /// generalization (its `local_quant`).
    /// The rigid type of `b` while its own annotated body is checked: a use there has no
    /// row (recheck: the scheme's type itself).
    pub(super) fn own_type(&self, b: Binder) -> Option<u32> {
        self.checking.iter().rev().find(|&&(c, _)| c == b).map(|&(_, t)| t)
    }

    pub(super) fn use_local(&mut self, e: ExprId, l: LocalId) -> u32 {
        let vars = self.gen_vars(self.local_gen[l]);
        self.instance(e, self.local_var[l], &vars)
    }

    /// A fresh instance of `v` with `vars` (its generic variables) copied, recorded as `e`'s
    /// row.
    pub(super) fn instance(&mut self, e: ExprId, v: u32, vars: &[u32]) -> u32 {
        self.instance_at(Some(e), v, vars)
    }

    /// [`Infer::instance`], with no row when `e` is `None` (an effect manager's check).
    pub(super) fn instance_at(&mut self, e: Option<ExprId>, v: u32, vars: &[u32]) -> u32 {
        let fresh: Vec<u32> = vars
            .iter()
            .map(|&g| {
                let c = match self.content[g as usize] {
                    Content::Rigid(_, class) | Content::Flex(class) => Content::Flex(class),
                    other => other,
                };
                self.fresh(c)
            })
            .collect();
        self.new_instance();
        for (&g, &f) in vars.iter().zip(&fresh) {
            self.set_copy(g, f);
        }
        // A use of a binder with no quantifiers has no row (the contract).
        if let Some(e) = e
            && !fresh.is_empty()
        {
            self.inst.push((e, fresh));
        }
        self.instantiate(v, 0)
    }

    /// Marks definition `d` generalized, recording its generic variables now.
    pub(super) fn def_generalized(&mut self, d: DefIndex) {
        self.def_gen[d] = self.record_gen(self.def_var[d]);
        self.def_done[d] = true;
    }

    /// Appends `v`'s generic variables (preorder of first occurrence) to the pool of
    /// generalized binders' variables; their range there.
    pub(super) fn record_gen(&mut self, v: u32) -> (u32, u32) {
        let mut vars = std::mem::take(&mut self.local_gen_pool);
        let start = vars.len() as u32;
        self.new_walk();
        self.generic_vars(v, &mut vars, 0);
        let range = (start, vars.len() as u32 - start);
        self.local_gen_pool = vars;
        range
    }

    /// Freezes the generic variables recorded in `range` onto `quants`; their range there.
    pub(super) fn freeze_gen(
        &mut self,
        range: (u32, u32),
        table: &mut TypeTable,
        memo: &mut [Option<TypeId>],
        quants: &mut Vec<TypeId>,
    ) -> nuni_ir::Range<TypeId> {
        let start = quants.len() as u32;
        let (from, len) = range;
        for k in from..from + len {
            let g = self.local_gen_pool[k as usize];
            quants.push(self.freeze(g, table, memo, 0));
        }
        nuni_ir::Range::new(start, quants.len() as u32 - start)
    }

    /// The generic variables [`Self::record_gen`] recorded in `range`.
    pub(super) fn gen_vars(&self, (from, len): (u32, u32)) -> Vec<u32> {
        self.local_gen_pool[from as usize..(from + len) as usize].to_vec()
    }

    /// Marks local `l` generalized, recording its generic variables now.
    pub(super) fn generalized(&mut self, l: LocalId) {
        self.local_gen[l] = self.record_gen(self.local_var[l]);
        self.local_poly[l] = true;
    }
}
