//! Unification (Robinson 1965) over the union-find, as in Huet 1976: two private structures
//! are linked before their members unify (a pair met again inside is then one root), and a
//! variable is bound only after the occurs check, which lowers the levels of what it binds to
//! (Rémy 1992). Elm's `compiler/src/Type/Unify.hs:185` (`actuallyUnify`) is the model: its
//! classes (`:288`, `:375`), its rigid variables (`:251`) and its records as rows (`:618`,
//! here `row`).
//!
//! Shared ground nodes are never written: unified with a private side, that side adopts their
//! structure, and two ground nodes compare structurally (`ground_eq`). A failure is reported
//! once, at the `expect` that met it, with both sides poisoned (I6); a cut is `Fail::TooDeep`,
//! the module's `Limit`.

use super::*;

impl Infer<'_> {
    /// Unifies `actual` with `expected` and reports a failure at `at`, the place the types
    /// meet; both sides then become the poison type, so the failure is reported once.
    pub(super) fn expect(&mut self, actual: Var, expected: Var, at: ByteRange, place: Place) {
        // Past the budget nothing is unified: both sides become `Error`, so a type left
        // unsolved is shown as unknown (`?`), not as a variable it never was.
        if self.over_budget(at) {
            self.poison(actual);
            self.poison(expected);
            return;
        }
        self.expected += 1;
        let explained = (self.explain.binary_search(&self.expected).is_ok())
            .then(|| self.explained(actual, expected, at, place));
        self.conflict = None;
        let Err(fail) = self.unify(actual, expected, 0) else { return };
        match fail {
            Fail::Mismatch => {
                let (found, wanted) = self.conflict.take().unwrap_or((actual, expected));
                let (found, wanted) = self.show_pair(found, wanted);
                let msg = messages::type_mismatch(&found, &wanted);
                self.failed.push(self.expected);
                match explained {
                    Some(d) => self.diags.push(Diagnostic { message: if d.message.is_empty() { msg } else { d.message.clone() }, ..d }),
                    None => self.report(codes::TYPE_MISMATCH, at, &msg),
                }
            }
            Fail::Infinite => self.report(codes::INFINITE_TYPE, at, messages::INFINITE_TYPE),
            Fail::TooDeep => self.limit(codes::TYPE_DEPTH_LIMIT, at, elmx_base::TYPE_DEPTH_MESSAGE),
        }
        self.poison(actual);
        self.poison(expected);
    }

    /// Makes `a` and `b` one type (`Unify.hs:29`), `depth` levels below the `expect` that
    /// asked; the innermost failing pair is noted for the message.
    pub(super) fn unify(&mut self, a: Var, b: Var, depth: u32) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return Ok(());
        }
        let (ga, gb) = (self.ground[a], self.ground[b]);
        let (ca, cb) = (self.content[a], self.content[b]);
        if ga && gb {
            // Never linked to each other: equal or not, structurally.
            if self.ground_eq(a, b, depth)? {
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
            // A cut walk could leave a cycle standing: the failure is the depth's.
            if !(ga || gb) && self.after_failed_link(a, b, ca, cb) {
                return Err(Fail::TooDeep);
            }
        }
        res
    }

    /// [`Self::unify`] of two distinct roots with their contents, case by case as Elm's
    /// `actuallyUnify` (`Unify.hs:185`) and `unifyStructure` (`:513`).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub(super) fn unify_roots(
        &mut self,
        a: Var,
        b: Var,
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
                self.content[a] = Error;
                self.content[b] = Error;
                self.parent[b] = a;
                Ok(())
            }
            (Flex(x), Flex(y)) => {
                let class = Self::meet(x, y).map_err(|()| Fail::Mismatch)?;
                let lvl = self.level[a].min(self.level[b]);
                self.parent[a] = b;
                self.level[b] = lvl;
                self.content[b] = Flex(class);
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
            (App(x, xs), App(y, ys)) if x == y && xs.len() == ys.len() => {
                self.unify_members(a, b, xs, ys, ga || gb, depth)
            }
            (Tuple(xs), Tuple(ys)) if xs.len() == ys.len() => {
                self.unify_members(a, b, xs, ys, ga || gb, depth)
            }
            (Unit, Unit) | (EmptyRecord, EmptyRecord) => {
                self.link(a, b);
                Ok(())
            }
            (Record(..), Record(..)) => self.unify_record(a, b, depth),
            _ => Err(Fail::Mismatch),
        }
    }

    /// Unifies the members `xs` and `ys` (equally long ranges of `pool`) of two roots and
    /// links them: first when neither is ground, after the members when one is (see the `Fn`
    /// case).
    pub(super) fn unify_members(
        &mut self,
        a: Var,
        b: Var,
        xs: VarRange,
        ys: VarRange,
        ground: bool,
        depth: u32,
    ) -> Result<(), Fail> {
        if !ground {
            self.link(a, b);
        }
        for i in 0..xs.len() {
            let (p, q) = (self.pool[xs.at(i)], self.pool[ys.at(i)]);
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
    pub(super) fn link(&mut self, a: Var, b: Var) {
        let (ga, gb) = (self.ground[a], self.ground[b]);
        debug_assert!(!(ga && gb), "two shared ground nodes are never linked");
        if ga || gb {
            let (g, v) = if ga { (a, b) } else { (b, a) };
            self.adopt(v, g);
            return;
        }
        let lvl = self.level[a].min(self.level[b]);
        self.parent[a] = b;
        self.level[b] = lvl;
    }

    /// Makes the private root `v` a shallow copy of the ground node `g`: the same content (its
    /// children are `g`'s, shared), so `v` stays its class's root. A class is never linked
    /// under a shared node: when a later unification of the class fails, the whole class
    /// becomes `Error`, as in Elm (where each use has its own copy), while `g` stays intact.
    pub(super) fn adopt(&mut self, v: Var, g: Var) {
        self.content[v] = self.content[g];
        self.fields_ground[v] = self.fields_ground[g];
    }

    /// Binds the variable `v` to the type `to`, after the occurs check, which lowers the levels
    /// in `to` to `v`'s.
    pub(super) fn bind(&mut self, v: Var, to: Var) -> Result<(), Fail> {
        if self.ground[to] {
            // `v` takes the shared node's structure as its own (no variable can occur in it):
            // its class keeps a private root, which a later failure can poison (I6).
            self.adopt(v, to);
            return Ok(());
        }
        let lvl = self.level[v];
        self.new_walk();
        self.occurs_adjust(v, to, lvl, 0)?;
        self.parent[v] = to;
        Ok(())
    }

    /// Checks that `v` does not occur in the structure of `t`, and lowers the levels of the
    /// variables there to `lvl` (Rémy's level adjustment; Elm's `Type/Occurs.hs:20`, run
    /// per `let` there, and `Solve.hs:333`, `adjustRank`).
    pub(super) fn occurs_adjust(
        &mut self,
        v: Var,
        t: Var,
        lvl: Level,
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
        if self.ground[r] {
            return Ok(());
        }
        if self.visited(r) {
            // Met again on the walk's own path: a cycle. Unification links two structures
            // before their children, so `t` against `List t` can close one through a link
            // (no variable is bound to a type containing it, so `r == v` never fires); Elm's
            // separate occurs pass reports it as an infinite type. The node is poisoned, so
            // the cycle does not outlive the error.
            if self.on_path[r] {
                self.content[r] = Content::Error;
                return Err(Fail::Infinite);
            }
            return Ok(());
        }
        if self.level[r] != Level::GENERIC && self.level[r] > lvl {
            self.level[r] = lvl;
        }
        self.on_path[r] = true;
        let content = self.content[r];
        let mut i = self.first_child(r);
        let mut out = Ok(());
        while let Some(c) = self.child(content, i) {
            out = self.occurs_adjust(v, c, lvl, depth + 1);
            if out.is_err() {
                break;
            }
            i += 1;
        }
        self.on_path[r] = false;
        out
    }

    /// Lowers the levels in `t`'s structure to `lvl`, stopping at a node already at or below it
    /// (a child is never above its parent, so nothing under it needs lowering). `top` always
    /// descends: the merged row's root has just been given the lower level by `link`.
    pub(super) fn lower(&mut self, t: Var, lvl: Level, depth: u32, top: bool) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let r = self.find(t);
        if self.ground[r] || self.visited(r) {
            return Ok(());
        }
        let l = self.level[r];
        if l == Level::GENERIC || (!top && l <= lvl) {
            return Ok(());
        }
        self.level[r] = l.min(lvl);
        let content = self.content[r];
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.lower(c, lvl, depth + 1, false)?;
            i += 1;
        }
        Ok(())
    }

    /// A flexible variable `v` of `class` meets the structure `s` (`Unify.hs:375`,
    /// `unifyFlexSuperStructure`): a nullary type the class admits; `List x` for `appendable`
    /// (any `x`) and for `comparable` and `compappend` (`x` comparable); a tuple for
    /// `comparable` (each member comparable); anything else is a mismatch.
    pub(super) fn class_structure(
        &mut self,
        v: Var,
        s: Var,
        class: Class,
        other: Content,
        depth: u32,
    ) -> Result<(), Fail> {
        use Class::*;
        let comparable_members: Vec<Var> = match other {
            Content::App(c, args) if args.is_empty() => {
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
            Content::App(c, args) if args.len() == 1 && self.cons[c as usize] == TyCon::LIST => {
                match class {
                    Number => return Err(Fail::Mismatch),
                    Appendable => Vec::new(),
                    Comparable | CompAppend => self.members(args),
                }
            }
            Content::Tuple(members) if class == Comparable => self.members(members),
            _ => return Err(Fail::Mismatch),
        };
        self.bind(v, s)?;
        for m in comparable_members {
            let c = self.flex(Some(Comparable));
            self.unify(m, c, depth + 1)?;
        }
        Ok(())
    }

    /// The meet of two classes, or `Err` when no type satisfies both (`Unify.hs:306`, the
    /// `FlexSuper` cases of `unifyFlexSuper`).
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

    /// Whether a rigid variable of class `rigid` satisfies the flexible class `flex`: the same
    /// class, or a rigid class every type of which is in `flex` (`number` in `comparable`,
    /// `compappend` in both). Elm's `combineRigidSupers` (`Unify.hs:343`), called rigid first
    /// from `unifyRigid` (`:260`) and `unifyFlexSuper` (`:298`).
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

    /// Whether two ground types are equal (memoized for the module: they never change). A cut
    /// is `TooDeep`, never "unequal": a comparison it decided would be a wrong TYPE MISMATCH,
    /// so nothing it compared is remembered.
    pub(super) fn ground_eq(&mut self, a: Var, b: Var, depth: u32) -> Result<bool, Fail> {
        // A ground node's children may be variables bound to ground types.
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return Ok(true);
        }
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let key = (a.min(b), a.max(b));
        if let Some(&eq) = self.ground_eq_memo.get(&key) {
            return Ok(eq);
        }
        self.work += 1;
        // Assumed equal while compared (a cycle cannot occur in ground types; this only
        // guards the memo). Removed on a cut, with every assumption above it.
        self.ground_eq_memo.insert(key, true);
        let eq = self.ground_eq_parts(a, b, depth);
        match eq {
            Ok(eq) => self.ground_eq_memo.insert(key, eq),
            Err(_) => self.ground_eq_memo.remove(&key),
        };
        eq
    }

    /// [`Self::ground_eq`] of two distinct roots, part by part.
    fn ground_eq_parts(&mut self, a: Var, b: Var, depth: u32) -> Result<bool, Fail> {
        use Content::*;
        Ok(match (self.content[a], self.content[b]) {
            (Fn(a1, a2), Fn(b1, b2)) => {
                self.ground_eq(a1, b1, depth + 1)? && self.ground_eq(a2, b2, depth + 1)?
            }
            (App(x, xs), App(y, ys)) => x == y && self.ground_eq_members(xs, ys, depth)?,
            (Tuple(xs), Tuple(ys)) => self.ground_eq_members(xs, ys, depth)?,
            (Unit, Unit) | (EmptyRecord, EmptyRecord) => true,
            (Record(..), Record(..)) => {
                let (fa, ea) = self.flatten(a, depth)?;
                let (fb, eb) = self.flatten(b, depth)?;
                if fa.len() != fb.len() {
                    return Ok(false);
                }
                for i in 0..fa.len() {
                    let (f, x) = self.fpool[fa.at(i)];
                    let (g, y) = self.fpool[fb.at(i)];
                    if f != g || !self.ground_eq(x, y, depth + 1)? {
                        return Ok(false);
                    }
                }
                self.ground_eq(ea, eb, depth + 1)?
            }
            _ => false,
        })
    }

    /// Whether the members `xs` and `ys` (ranges of `pool`) are pairwise equal ground types.
    fn ground_eq_members(&mut self, xs: VarRange, ys: VarRange, depth: u32) -> Result<bool, Fail> {
        if xs.len() != ys.len() {
            return Ok(false);
        }
        for i in 0..xs.len() {
            let (p, q) = (self.pool[xs.at(i)], self.pool[ys.at(i)]);
            if !self.ground_eq(p, q, depth + 1)? {
                return Ok(false);
            }
        }
        Ok(true)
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

    /// Two private structures are linked before their members unify; when a member fails,
    /// the link stays, and it may have closed a cycle (`Just v` against `Just ( "s", v )`
    /// fails at `"s"` after linking v's tuple under the other) that no later walk meets.
    /// Every such cycle passes through the merged root: a walk from it poisons the nodes that
    /// close one, and only those (a node merely in a failed pair stays as it is, as in Elm, so
    /// later uses of it still report their own errors). Out of line: failures are rare, and
    /// `unify`'s frame is the hottest of inference. Returns whether the walk was cut.
    #[cold]
    #[inline(never)]
    pub(super) fn after_failed_link(&mut self, a: Var, b: Var, ca: Content, cb: Content) -> bool {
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
                return self.break_cycles(m, 0);
            }
        }
        false
    }

    /// Poisons every node of `v`'s structure that closes a cycle back onto the walk's path;
    /// returns whether the walk was cut at the depth (a cycle below may still stand).
    pub(super) fn break_cycles(&mut self, v: Var, depth: u32) -> bool {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return true;
        }
        let r = self.find(v);
        if self.ground[r] {
            return false;
        }
        if self.visited(r) {
            if self.on_path[r] {
                self.content[r] = Content::Error;
            }
            return false;
        }
        self.on_path[r] = true;
        let content = self.content[r];
        let mut i = self.first_child(r);
        let mut cut = false;
        while let Some(c) = self.child(content, i) {
            cut |= self.break_cycles(c, depth + 1);
            i += 1;
        }
        self.on_path[r] = false;
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `List (List (List Int))`, built anew: a ground node of its own.
    fn nested_list(inf: &mut Infer<'_>) -> Var {
        let mut t = inf.app(TyCon::INT, &[]);
        for _ in 0..3 {
            t = inf.app(TyCon::LIST, &[t]);
        }
        t
    }

    // regress: E6 CP2 N3
    #[test]
    fn a_cut_ground_comparison_remembers_nothing() {
        let (hir, interner, ifaces) = (Hir::default(), Interner::new(), HashMap::default());
        let tycon = |_: &Hir, _: elmx_ir::GlobalRef| TyCon::INT;
        let mut inf = Infer::new(&hir, FileId(0), &interner, &[], &ifaces, &[], &tycon);
        let (a, b) = (nested_list(&mut inf), nested_list(&mut inf));
        // Started two levels above the depth, the comparison cuts at its third pair: the two
        // pairs above it were assumed equal while compared, and must not stay so.
        assert!(matches!(inf.ground_eq(a, b, MAX_TYPE_DEPTH - 2), Err(Fail::TooDeep)));
        assert!(inf.ground_eq_memo.is_empty(), "{:?}", inf.ground_eq_memo);
        // From the root, the same comparison completes and remembers each distinct pair.
        assert!(matches!(inf.ground_eq(a, b, 0), Ok(true)));
        assert_eq!(inf.ground_eq_memo.len(), 3);
    }
}
