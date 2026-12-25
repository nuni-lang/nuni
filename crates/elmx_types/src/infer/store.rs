//! The store: type variables as a union-find over flat arrays (`parent`, `level`, `content`,
//! `ground`, one entry per variable) with path halving (Tarjan and van Leeuwen 1984), their
//! child pools, and the scratch marks walks and instantiations use. Elm keeps a descriptor per
//! variable behind an `IORef` (`compiler/src/Type/UnionFind.hs:62`, `repr`; the descriptor,
//! `Type/Type.hs:107`); here each field is a column, so a walk reads only what it needs.
//!
//! The typing walk (`expr`, `pattern`, `group`, `annotation`) reads variables only through
//! these functions; the solver (`unify`, `row`, `generalize`, `import`, `freeze`) works on the
//! arrays directly, as the representation it maintains.

use super::*;

impl Infer<'_> {
    /// A new variable of content `c` at the current level, its own root.
    pub(super) fn fresh(&mut self, c: Content) -> Var {
        // `parent` issues the variable (its one overflow check); the parallel arrays follow.
        let v = self.parent.next_index();
        self.parent.extend_one(v);
        self.level.extend_one(self.cur_level);
        self.content.extend_one(c);
        self.marks.push();
        self.on_path.extend_one(false);
        self.copy.push(Var::NONE);
        self.ground.extend_one(false);
        self.fields_ground.extend_one(false);
        v
    }

    /// A ground node: level [`Level::TOP`], shared, its structure never changed by
    /// unification.
    pub(super) fn fresh_ground(&mut self, c: Content) -> Var {
        let v = self.fresh(c);
        self.level[v] = Level::TOP;
        self.ground[v] = true;
        v
    }

    /// A fresh flexible variable.
    pub(super) fn flex(&mut self) -> Var {
        self.fresh(Content::Flex)
    }

    /// `n` fresh flexible variables (a declaration's parameters at a use).
    pub(super) fn flexes(&mut self, n: usize) -> Vec<Var> {
        (0..n).map(|_| self.flex()).collect()
    }

    /// A structure node, ground when all its children are.
    pub(super) fn node(&mut self, c: Content) -> Var {
        let mut i = 0;
        let mut ground = true;
        while let Some(x) = self.child(c, i) {
            let r = self.find(x);
            if !self.ground[r] {
                ground = false;
                break;
            }
            i += 1;
        }
        let v = if ground { self.fresh_ground(c) } else { self.fresh(c) };
        if let Content::Record(fields, _) = c {
            self.fields_ground[v] = ground
                || fields.indices().all(|k| {
                    let x = self.fpool[k].1;
                    let r = self.find(x);
                    self.ground[r]
                });
        }
        v
    }

    /// A record node over a sub-range of a range whose fields are known to be all ground or
    /// not (`fields_ground`), decided without scanning them.
    pub(super) fn sub_record(&mut self, fields: FieldRange, ext: Var, fields_ground: bool) -> Var {
        let e = self.find(ext);
        let c = Content::Record(fields, ext);
        let v = if fields_ground && self.ground[e] { self.fresh_ground(c) } else { self.fresh(c) };
        self.fields_ground[v] = fields_ground;
        v
    }

    /// `c` applied to `args`: a nullary constructor's one shared ground node, else a node.
    pub(super) fn app(&mut self, c: TyCon, args: &[Var]) -> Var {
        let id = self.con_id(c);
        self.app_id(id, args)
    }

    /// [`Infer::app`] of the constructor `cons[id]`.
    pub(super) fn app_id(&mut self, id: u32, args: &[Var]) -> Var {
        if args.is_empty() {
            if let Some(&v) = self.nullary.get(&id) {
                return v;
            }
            let v = self.fresh_ground(Content::App(id, VarRange::EMPTY));
            self.nullary.insert(id, v);
            return v;
        }
        let args = self.range(args);
        self.node(Content::App(id, args))
    }

    /// `head` applied to `args`: a constructor's or a variable's application extended
    /// (`Result e` applied to `a` is `Result e a`), a variable's made, the poison type kept.
    /// So a `VarApp` node is made only over a variable, and never ground. Nothing else takes
    /// arguments (kinds rule it out): the poison type.
    pub(super) fn var_app(&mut self, head: Var, args: &[Var]) -> Var {
        if args.is_empty() {
            return head;
        }
        let h = self.find(head);
        match self.content[h] {
            Content::App(c, pre) => {
                let all = [self.members(pre).as_slice(), args].concat();
                self.app_id(c, &all)
            }
            Content::VarApp(f, pre) => {
                let all = [self.members(pre).as_slice(), args].concat();
                self.var_app(f, &all)
            }
            Content::Flex | Content::Rigid(..) => {
                let args = self.range(args);
                self.node(Content::VarApp(h, args))
            }
            _ => self.fresh(Content::Error),
        }
    }

    /// The content of root `r`, an application of a variable since bound to a constructor's
    /// or another variable's application first rewritten in place into the application it
    /// now is (the node stands for the same type; only its form changes).
    pub(super) fn resolved(&mut self, r: Var) -> Content {
        while let Content::VarApp(f, args) = self.content[r] {
            let h = self.find(f);
            let pre = match self.content[h] {
                Content::App(_, pre) | Content::VarApp(_, pre) => pre,
                Content::Error => {
                    self.content[r] = Content::Error;
                    break;
                }
                _ => break,
            };
            let all = [self.members(pre), self.members(args)].concat();
            let all = self.range(&all);
            self.content[r] = match self.content[h] {
                Content::App(c, _) => Content::App(c, all),
                Content::VarApp(g, _) => Content::VarApp(g, all),
                _ => unreachable!("an application"),
            };
        }
        self.content[r]
    }

    /// A record of `fields` (in any order; sorted here by rank) over `ext`, or `ext` itself
    /// when there are none.
    pub(super) fn record(&mut self, mut fields: Vec<(Symbol, Var)>, ext: Var) -> Var {
        if fields.is_empty() {
            return ext;
        }
        fields.sort_by_key(|&(f, _)| self.rank(f));
        let fields = FieldRange::append(&mut self.fpool, &fields);
        self.node(Content::Record(fields, ext))
    }

    /// The index of type constructor `c` in `cons`, added on first use.
    pub(super) fn con_id(&mut self, c: TyCon) -> u32 {
        let next = self.cons.len() as u32;
        let id = *self.con_ids.entry(c).or_insert(next);
        if id == next {
            self.cons.push(c);
        }
        id
    }

    /// Appends `xs` to `pool`; their range there.
    pub(super) fn range(&mut self, xs: &[Var]) -> VarRange {
        VarRange::append(&mut self.pool, xs)
    }

    /// The root of `v`'s class, halving the path on the way.
    pub(super) fn find(&mut self, mut v: Var) -> Var {
        while self.parent[v] != v {
            let gp = self.parent[self.parent[v]];
            self.parent[v] = gp;
            v = gp;
        }
        v
    }

    /// A variable's content (of `v` itself: callers pass a root from [`Infer::find`]).
    #[inline]
    pub(super) fn content_of(&self, v: Var) -> Content {
        self.content[v]
    }

    /// A variable's level.
    #[inline]
    pub(super) fn level_of(&self, v: Var) -> Level {
        self.level[v]
    }

    /// Whether a variable is a shared ground node.
    #[inline]
    pub(super) fn is_ground(&self, v: Var) -> bool {
        self.ground[v]
    }

    /// A record's fields, a range of `fpool`.
    #[inline]
    pub(super) fn fields(&self, fields: FieldRange) -> &[(Symbol, Var)] {
        &self.fpool[fields.indices()]
    }

    /// The pool entries of `range`, copied (the pool may grow while they are used).
    pub(super) fn members(&self, range: VarRange) -> Vec<Var> {
        self.pool[range.indices()].to_vec()
    }

    /// `f`'s place in the field order. The rank covers the session interner (the driver
    /// asserts it), so a symbol past it is a bug: debug builds stop there; release builds
    /// order it last.
    pub(super) fn rank(&self, f: Symbol) -> u32 {
        let rank = self.field_rank.get(f.as_u32() as usize).copied();
        debug_assert!(rank.is_some(), "field {f:?} is outside the field rank");
        rank.unwrap_or(u32::MAX)
    }

    /// Child `i` of a structured content, if it has one: walks index children instead of
    /// collecting them (the pool only grows, so an index stays valid while they recurse).
    pub(super) fn child(&self, c: Content, i: u32) -> Option<Var> {
        match c {
            Content::Fn(a, _) if i == 0 => Some(a),
            Content::Fn(_, b) if i == 1 => Some(b),
            Content::VarApp(f, _) if i == 0 => Some(f),
            Content::VarApp(_, xs) if i <= xs.len() => Some(self.pool[xs.at(i - 1)]),
            Content::App(_, xs) | Content::Tuple(xs) if i < xs.len() => Some(self.pool[xs.at(i)]),
            Content::Record(fs, _) if i < fs.len() => Some(self.fpool[fs.at(i)].1),
            Content::Record(fs, ext) if i == fs.len() => Some(ext),
            _ => None,
        }
    }

    /// The first child a type walk visits in node `r`: a record whose fields are all ground
    /// has variables only in its extension (walks skip its fields).
    pub(super) fn first_child(&self, r: Var) -> u32 {
        match self.content[r] {
            Content::Record(fs, _) if self.fields_ground[r] => fs.len(),
            _ => 0,
        }
    }

    /// Starts a new walk: every variable becomes unvisited.
    pub(super) fn new_walk(&mut self) {
        self.marks.clear();
    }

    /// Marks `r` visited in the current walk; returns whether it already was.
    pub(super) fn visited(&mut self, r: Var) -> bool {
        self.marks.insert(r)
    }

    /// Starts an instantiation: no variable has a copy yet.
    pub(super) fn new_instance(&mut self) {
        self.copy.clear();
    }

    /// Records `c` as `r`'s copy in the current instantiation.
    pub(super) fn set_copy(&mut self, r: Var, c: Var) {
        self.copy.set(r, c);
    }

    /// `r`'s copy in the current instantiation, if made.
    pub(super) fn copy_of(&self, r: Var) -> Option<Var> {
        self.copy.get(r)
    }

    /// Makes `v`'s class the poison type, so a failure is reported once (I6).
    pub(super) fn poison(&mut self, v: Var) {
        let r = self.find(v);
        // A private node never has a ground parent (`adopt`): its class's own root is
        // poisoned; a shared ground type stays intact (other uses never see this failure).
        debug_assert!(v == r || !self.ground[r], "a private node under a ground one");
        if !self.ground[r] {
            // An applied variable's failure is its variable's too: nothing else is reported
            // of it (an ambiguous predicate on it, say).
            if let Content::VarApp(f, _) = self.content[r] {
                let h = self.find(f);
                if !self.ground[h] {
                    self.content[h] = Content::Error;
                }
            }
            self.content[r] = Content::Error;
        }
    }
}
