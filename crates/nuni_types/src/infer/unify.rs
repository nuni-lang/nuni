//! Unification (`compiler/src/Type/Unify.hs`): classes joined as Elm joins them, the occurs
//! check and level adjustment on binding, shared ground nodes never written, and a failure
//! reported once with both sides poisoned (I6).

use super::*;

impl Infer<'_> {
    /// Checks that `v` does not occur in the structure of `root`, and lowers the levels of
    /// the variables there to `lvl` (Rémy's level adjustment). Depth-bounded.
    pub(super) fn occurs_adjust(
        &mut self,
        v: u32,
        t: u32,
        lvl: u32,
        depth: u32,
    ) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let r = self.find(t);
        if r == v {
            return Err(Fail::Infinite);
        }
        // A ground type holds no variable, and its levels are already the lowest.
        if self.ground[r as usize] {
            return Ok(());
        }
        if self.mark[r as usize] == self.epoch {
            // Met again on the walk's own path: a cycle. Unification links two structures
            // before their children, so `t` against `List t` can close one through a link
            // (no variable is bound to a type containing it, so `r == v` never fires); Elm's
            // separate occurs pass reports it as an infinite type. The node is poisoned, so
            // the cycle does not outlive the error.
            if self.on_path[r as usize] {
                self.content[r as usize] = Content::Error;
                return Err(Fail::Infinite);
            }
            return Ok(());
        }
        self.mark[r as usize] = self.epoch;
        if self.level[r as usize] != GENERIC && self.level[r as usize] > lvl {
            self.level[r as usize] = lvl;
        }
        self.on_path[r as usize] = true;
        let content = self.content[r as usize];
        let mut i = self.first_child(r);
        let mut out = Ok(());
        while let Some(c) = self.child(content, i) {
            out = self.occurs_adjust(v, c, lvl, depth + 1);
            if out.is_err() {
                break;
            }
            i += 1;
        }
        self.on_path[r as usize] = false;
        out
    }

    /// Lowers the levels in `t`'s structure to `lvl`, stopping at a node already at or below it
    /// (a child is never above its parent, so nothing under it needs lowering). `top` always
    /// descends: the merged row's root has just been given the lower level by `link`.
    pub(super) fn lower(&mut self, t: u32, lvl: u32, depth: u32, top: bool) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let r = self.find(t);
        if self.ground[r as usize] || self.visited(r) {
            return Ok(());
        }
        let l = self.level[r as usize];
        if l == GENERIC || (!top && l <= lvl) {
            return Ok(());
        }
        self.level[r as usize] = l.min(lvl);
        let content = self.content[r as usize];
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.lower(c, lvl, depth + 1, false)?;
            i += 1;
        }
        Ok(())
    }

    /// A flexible variable `v` of `class` meets the structure `s` (`Unify.hs`
    /// `unifyFlexSuperStructure`): a nullary type the class admits; `List x` for `appendable`
    /// (any `x`) and for `comparable` and `compappend` (`x` comparable); a tuple for
    /// `comparable` (each member comparable); anything else is a mismatch.
    pub(super) fn class_structure(
        &mut self,
        v: u32,
        s: u32,
        class: Class,
        other: Content,
        depth: u32,
    ) -> Result<(), Fail> {
        use Class::*;
        let comparable_members: Vec<u32> = match other {
            Content::App(c, _, 0) => {
                let con = self.cons[c as usize];
                let admits = match class {
                    Number => con == TyCon::INT || con == TyCon::FLOAT,
                    Comparable => {
                        [TyCon::INT, TyCon::FLOAT, TyCon::CHAR, TyCon::STRING].contains(&con)
                    }
                    Appendable | CompAppend => con == TyCon::STRING,
                };
                if !admits {
                    return Err(Fail::Mismatch);
                }
                Vec::new()
            }
            Content::App(c, start, 1) if self.cons[c as usize] == TyCon::LIST => match class {
                Number => return Err(Fail::Mismatch),
                Appendable => Vec::new(),
                Comparable | CompAppend => self.members(start, 1),
            },
            Content::Tuple(start, len) if class == Comparable => self.members(start, len),
            _ => return Err(Fail::Mismatch),
        };
        self.bind(v, s)?;
        for m in comparable_members {
            let c = self.fresh(Content::Flex(Some(Comparable)));
            self.unify(m, c, depth + 1)?;
        }
        Ok(())
    }

    /// The meet of two classes, or `Err` when no type satisfies both.
    pub(super) fn meet(a: Option<Class>, b: Option<Class>) -> Result<Option<Class>, ()> {
        use Class::*;
        Ok(match (a, b) {
            (None, x) | (x, None) => x,
            (Some(x), Some(y)) if x == y => Some(x),
            (Some(Number), Some(Comparable)) | (Some(Comparable), Some(Number)) => Some(Number),
            (Some(Comparable), Some(Appendable)) | (Some(Appendable), Some(Comparable)) => {
                Some(CompAppend)
            }
            (Some(CompAppend), Some(Comparable | Appendable))
            | (Some(Comparable | Appendable), Some(CompAppend)) => Some(CompAppend),
            _ => return Err(()),
        })
    }

    /// Whether a rigid variable of class `rigid` satisfies the flexible class `flex`.
    pub(super) fn rigid_satisfies(rigid: Option<Class>, flex: Option<Class>) -> bool {
        use Class::*;
        match (flex, rigid) {
            (None, _) => true,
            (Some(f), Some(r)) if f == r => true,
            (Some(Comparable), Some(Number | CompAppend)) => true,
            (Some(Appendable), Some(CompAppend)) => true,
            _ => false,
        }
    }

    pub(super) fn bind(&mut self, v: u32, to: u32) -> Result<(), Fail> {
        if self.ground[to as usize] {
            // `v` takes the shared node's structure as its own (no variable can occur in it):
            // its class keeps a private root, which a later failure can poison (I6).
            self.adopt(v, to);
            return Ok(());
        }
        let lvl = self.level[v as usize];
        self.new_walk();
        self.occurs_adjust(v, to, lvl, 0)?;
        self.parent[v as usize] = to;
        Ok(())
    }

    /// Makes the private root `v` a shallow copy of the ground node `g`: the same content (its
    /// children are `g`'s, shared), so `v` stays its class's root. A class is never linked
    /// under a shared node: when a later unification of the class fails, the whole class
    /// becomes `Error`, as in Elm (where each use has its own copy), while `g` stays intact.
    pub(super) fn adopt(&mut self, v: u32, g: u32) {
        self.content[v as usize] = self.content[g as usize];
        self.fields_ground[v as usize] = self.fields_ground[g as usize];
    }

    pub(super) fn unify(&mut self, a: u32, b: u32, depth: u32) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return Ok(());
        }
        let (ga, gb) = (self.ground[a as usize], self.ground[b as usize]);
        let (ca, cb) = (self.content[a as usize], self.content[b as usize]);
        if ga && gb {
            // Never linked to each other: equal or not, structurally.
            if self.ground_eq(a, b, depth) {
                return Ok(());
            }
            self.note_conflict(ca, cb);
            return Err(Fail::Mismatch);
        }
        let res = self.unify_roots(a, b, ca, cb, ga, gb, depth);
        if let Err(fail) = &res {
            if matches!(fail, Fail::Mismatch) {
                self.note_conflict(ca, cb);
            }
            if !(ga || gb) {
                self.after_failed_link(a, b, ca, cb);
            }
        }
        res
    }

    /// Two private structures are linked before their members unify; when a member fails,
    /// the link stays, and it may have closed a cycle (`Just v` against `Just ( "s", v )`
    /// fails at `"s"` after linking v's tuple under the other) that no later walk meets.
    /// Every such cycle passes through the merged root: a walk from it poisons the nodes that
    /// close one, and only those (a node merely in a failed pair stays as it is, as in Elm, so
    /// later uses of it still report their own errors). Out of line: failures are rare, and
    /// `unify`'s frame is the hottest of inference.
    #[cold]
    #[inline(never)]
    pub(super) fn after_failed_link(&mut self, a: u32, b: u32, ca: Content, cb: Content) {
        let structure = |c: Content| {
            matches!(
                c,
                Content::Fn(..) | Content::App(..) | Content::Tuple(..) | Content::Record(..)
            )
        };
        if structure(ca) && structure(cb) {
            let m = self.find(a);
            if m == self.find(b) {
                self.new_walk();
                self.break_cycles(m, 0);
            }
        }
    }

    /// Records the innermost failing pair (the first noted), as copies of the contents the two
    /// roots had before this unification linked them (linking happens before the children are
    /// compared, so the roots themselves may now be one).
    #[cold]
    #[inline(never)]
    fn note_conflict(&mut self, ca: Content, cb: Content) {
        if self.conflict.is_none() {
            let (a, b) = (self.fresh(ca), self.fresh(cb));
            self.conflict = Some((a, b));
        }
    }

    /// Poisons every node of `v`'s structure that closes a cycle back onto the walk's path.
    pub(super) fn break_cycles(&mut self, v: u32, depth: u32) {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.ground[r as usize] {
            return;
        }
        if self.mark[r as usize] == self.epoch {
            if self.on_path[r as usize] {
                self.content[r as usize] = Content::Error;
            }
            return;
        }
        self.mark[r as usize] = self.epoch;
        self.on_path[r as usize] = true;
        let content = self.content[r as usize];
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.break_cycles(c, depth + 1);
            i += 1;
        }
        self.on_path[r as usize] = false;
    }

    /// [`Self::unify`] of two distinct roots with their contents.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub(super) fn unify_roots(
        &mut self,
        a: u32,
        b: u32,
        ca: Content,
        cb: Content,
        ga: bool,
        gb: bool,
        depth: u32,
    ) -> Result<(), Fail> {
        use Content::*;
        match (ca, cb) {
            // A ground side absorbs nothing: the poison stays on the other side.
            (Error, _) | (_, Error) if ga || gb => Ok(()),
            (Error, _) | (_, Error) => {
                self.content[a as usize] = Error;
                self.content[b as usize] = Error;
                self.parent[b as usize] = a;
                Ok(())
            }
            (Flex(x), Flex(y)) => {
                let class = Self::meet(x, y).map_err(|()| Fail::Mismatch)?;
                let lvl = self.level[a as usize].min(self.level[b as usize]);
                self.parent[a as usize] = b;
                self.level[b as usize] = lvl;
                self.content[b as usize] = Flex(class);
                Ok(())
            }
            (Flex(x), Rigid(_, r)) => {
                if Self::rigid_satisfies(r, x) {
                    self.bind(a, b)
                } else {
                    Err(Fail::Mismatch)
                }
            }
            (Rigid(_, r), Flex(x)) => {
                if Self::rigid_satisfies(r, x) {
                    self.bind(b, a)
                } else {
                    Err(Fail::Mismatch)
                }
            }
            (Flex(None), _) => self.bind(a, b),
            (_, Flex(None)) => self.bind(b, a),
            (Flex(Some(class)), other) => self.class_structure(a, b, class, other, depth),
            (other, Flex(Some(class))) => self.class_structure(b, a, class, other, depth),
            // Against a ground type the private side is linked only once its parts unify (as
            // Elm merges after them): a failure leaves it its own root, for `expect` to poison,
            // instead of hidden under the shared node.
            (Fn(a1, a2), Fn(b1, b2)) => {
                let early = !(ga || gb);
                if early {
                    self.link(a, b);
                }
                self.unify(a1, b1, depth + 1)?;
                self.unify(a2, b2, depth + 1)?;
                if !early {
                    self.link(a, b);
                }
                Ok(())
            }
            (App(x, xs, xl), App(y, ys, yl)) if x == y && xl == yl => {
                self.unify_members(a, b, xs, ys, xl, ga || gb, depth)
            }
            (Tuple(xs, xl), Tuple(ys, yl)) if xl == yl => {
                self.unify_members(a, b, xs, ys, xl, ga || gb, depth)
            }
            (Unit, Unit) | (EmptyRecord, EmptyRecord) => {
                self.link(a, b);
                Ok(())
            }
            (Record(..), Record(..)) => self.unify_record(a, b, depth),
            _ => Err(Fail::Mismatch),
        }
    }

    /// Unifies the members `pool[xs..]` and `pool[ys..]` of two roots and links them: first
    /// when neither is ground, after the members when one is (see the `Fn` case).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn unify_members(
        &mut self,
        a: u32,
        b: u32,
        xs: u32,
        ys: u32,
        len: u32,
        ground: bool,
        depth: u32,
    ) -> Result<(), Fail> {
        if !ground {
            self.link(a, b);
        }
        for i in 0..len {
            let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
            self.unify(p, q, depth + 1)?;
        }
        if ground {
            self.link(a, b);
        }
        Ok(())
    }

    /// Links two roots being unified. Against a ground one, the private side copies its
    /// structure and stays a root ([`Self::adopt`]). Otherwise the root takes the lower of the
    /// two levels: whatever reached either side reaches it (a root left at the higher level
    /// would be generalized while the lower side's binders still see it).
    pub(super) fn link(&mut self, a: u32, b: u32) {
        let (ga, gb) = (self.ground[a as usize], self.ground[b as usize]);
        debug_assert!(!(ga && gb), "two shared ground nodes are never linked");
        if ga || gb {
            let (g, v) = if ga { (a, b) } else { (b, a) };
            self.adopt(v, g);
            return;
        }
        let lvl = self.level[a as usize].min(self.level[b as usize]);
        self.parent[a as usize] = b;
        self.level[b as usize] = lvl;
    }

    /// Whether two ground types are equal (memoized for the module: they never change).
    pub(super) fn ground_eq(&mut self, a: u32, b: u32, depth: u32) -> bool {
        // A ground node's children may be variables bound to ground types.
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return true;
        }
        if depth >= MAX_TYPE_DEPTH {
            return false;
        }
        let key = (a.min(b), a.max(b));
        if let Some(&eq) = self.ground_eq_memo.get(&key) {
            return eq;
        }
        self.work += 1;
        // Assumed equal while compared (a cycle cannot occur in ground types; this only
        // guards the memo).
        self.ground_eq_memo.insert(key, true);
        use Content::*;
        let eq = match (self.content[a as usize], self.content[b as usize]) {
            (Fn(a1, a2), Fn(b1, b2)) => {
                self.ground_eq(a1, b1, depth + 1) && self.ground_eq(a2, b2, depth + 1)
            }
            (App(x, xs, xl), App(y, ys, yl)) => {
                x == y
                    && xl == yl
                    && (0..xl).all(|i| {
                        let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
                        self.ground_eq(p, q, depth + 1)
                    })
            }
            (Tuple(xs, xl), Tuple(ys, yl)) => {
                xl == yl
                    && (0..xl).all(|i| {
                        let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
                        self.ground_eq(p, q, depth + 1)
                    })
            }
            (Unit, Unit) | (EmptyRecord, EmptyRecord) => true,
            (Record(..), Record(..)) => match (self.flatten(a, depth), self.flatten(b, depth)) {
                (Ok((sa, la, ea)), Ok((sb, lb, eb))) => {
                    la == lb
                        && (0..la).all(|i| {
                            let (f, x) = self.fpool[(sa + i) as usize];
                            let (g, y) = self.fpool[(sb + i) as usize];
                            f == g && self.ground_eq(x, y, depth + 1)
                        })
                        && self.ground_eq(ea, eb, depth + 1)
                }
                _ => false,
            },
            _ => false,
        };
        self.ground_eq_memo.insert(key, eq);
        eq
    }

    /// Unifies and reports a failure at `at`; the parts become `Error` so it is reported once.
    pub(super) fn expect(&mut self, actual: u32, expected: u32, at: (u32, u32)) {
        // Past the budget nothing is unified: both sides become `Error`, so a type left
        // unsolved is shown as unknown (`?`), not as a variable it never was.
        if self.over_budget(at) {
            self.poison(actual);
            self.poison(expected);
            return;
        }
        self.conflict = None;
        let Err(fail) = self.unify(actual, expected, 0) else { return };
        match fail {
            Fail::Mismatch => {
                let (found, wanted) = self.conflict.take().unwrap_or((actual, expected));
                let (found, wanted) = self.show_pair(found, wanted);
                let msg = format!("found `{found}` where `{wanted}` is expected");
                self.report(codes::TYPE_MISMATCH, at, &msg)
            }
            Fail::Infinite => {
                self.report(codes::INFINITE_TYPE, at, "this would need an infinite type")
            }
            Fail::TooDeep => self.limit(
                codes::TYPE_DEPTH_LIMIT,
                at,
                "this type is nested more than 10,000 levels deep",
            ),
        }
        // Both sides become the poison type, so the failure is reported once.
        self.poison(actual);
        self.poison(expected);
    }
}
