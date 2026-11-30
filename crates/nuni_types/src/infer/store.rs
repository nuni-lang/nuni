//! The store: type variables as a union-find over flat arrays (`parent`, `level`, `content`,
//! `ground`) with path halving, their child pools, and the scratch marks walks and
//! instantiations use. The typing walk (`expr`, `pattern`, `group`, `annotation`) reads
//! variables only through it; the solver (`unify`, `row`, `generalize`, `import`, `freeze`)
//! works on the arrays directly, as the representation it maintains.

use super::*;

impl Infer<'_> {
    /// A variable's content (of `v` itself: callers pass a root from [`Infer::find`]).
    #[inline]
    pub(super) fn content_of(&self, v: u32) -> Content {
        self.content[v as usize]
    }

    /// A variable's level.
    #[inline]
    pub(super) fn level_of(&self, v: u32) -> u32 {
        self.level[v as usize]
    }

    /// Whether a variable is a shared ground node.
    #[inline]
    pub(super) fn is_ground(&self, v: u32) -> bool {
        self.ground[v as usize]
    }

    /// A record's fields, `fpool[start..start + len]`.
    #[inline]
    pub(super) fn fields(&self, start: u32, len: u32) -> &[(Symbol, u32)] {
        &self.fpool[start as usize..(start + len) as usize]
    }

    pub(super) fn con_id(&mut self, c: TyCon) -> u32 {
        let next = self.cons.len() as u32;
        let id = *self.con_ids.entry(c).or_insert(next);
        if id == next {
            self.cons.push(c);
        }
        id
    }

    pub(super) fn range(&mut self, xs: &[u32]) -> (u32, u32) {
        let start = self.pool.len() as u32;
        self.pool.extend_from_slice(xs);
        (start, xs.len() as u32)
    }

    /// A fresh `c args`.
    pub(super) fn app(&mut self, c: TyCon, args: &[u32]) -> u32 {
        let id = self.con_id(c);
        if args.is_empty() {
            if let Some(&v) = self.nullary.get(&id) {
                return v;
            }
            let v = self.fresh_ground(Content::App(id, 0, 0));
            self.nullary.insert(id, v);
            return v;
        }
        let (start, len) = self.range(args);
        self.node(Content::App(id, start, len))
    }

    /// A ground node: level 0, shared, its structure never changed by unification.
    pub(super) fn fresh_ground(&mut self, c: Content) -> u32 {
        let v = self.fresh(c);
        self.level[v as usize] = 0;
        self.ground[v as usize] = true;
        v
    }

    /// A structure node, ground when all its children are.
    pub(super) fn node(&mut self, c: Content) -> u32 {
        let mut i = 0;
        let mut ground = true;
        while let Some(x) = self.child(c, i) {
            let r = self.find(x);
            if !self.ground[r as usize] {
                ground = false;
                break;
            }
            i += 1;
        }
        let v = if ground { self.fresh_ground(c) } else { self.fresh(c) };
        if let Content::Record(start, len, _) = c {
            self.fields_ground[v as usize] = ground
                || (start..start + len).all(|k| {
                    let x = self.fpool[k as usize].1;
                    let r = self.find(x);
                    self.ground[r as usize]
                });
        }
        v
    }

    /// A record node over a sub-range of a range whose fields are known to be all ground or
    /// not (`fields_ground`), decided without scanning them.
    pub(super) fn sub_record(
        &mut self,
        start: u32,
        len: u32,
        ext: u32,
        fields_ground: bool,
    ) -> u32 {
        let e = self.find(ext);
        let c = Content::Record(start, len, ext);
        let v = if fields_ground && self.ground[e as usize] {
            self.fresh_ground(c)
        } else {
            self.fresh(c)
        };
        self.fields_ground[v as usize] = fields_ground;
        v
    }

    /// `f`'s place in the field order. The rank covers the session interner (the driver
    /// asserts it), so a symbol past it is a bug: debug builds stop there; release builds
    /// order it last, as before.
    pub(super) fn rank(&self, f: Symbol) -> u32 {
        let rank = self.field_rank.get(f.as_u32() as usize).copied();
        debug_assert!(rank.is_some(), "field {f:?} is outside the field rank");
        rank.unwrap_or(u32::MAX)
    }

    /// A record of `fields` (in any order; sorted here by rank) over `ext`, or `ext` itself
    /// when there are none.
    pub(super) fn record(&mut self, mut fields: Vec<(Symbol, u32)>, ext: u32) -> u32 {
        if fields.is_empty() {
            return ext;
        }
        fields.sort_by_key(|&(f, _)| self.rank(f));
        let start = self.fpool.len() as u32;
        let len = fields.len() as u32;
        self.fpool.extend(fields);
        self.node(Content::Record(start, len, ext))
    }

    /// The pool entries of `(start, len)`, copied (the pool may grow while they are used).
    pub(super) fn members(&self, start: u32, len: u32) -> Vec<u32> {
        self.pool[start as usize..(start + len) as usize].to_vec()
    }

    /// Child `i` of a structured content, if it has one: walks index children instead of
    /// collecting them (the pool only grows, so an index stays valid while they recurse).
    pub(super) fn child(&self, c: Content, i: u32) -> Option<u32> {
        match c {
            Content::Fn(a, _) if i == 0 => Some(a),
            Content::Fn(_, b) if i == 1 => Some(b),
            Content::App(_, start, len) | Content::Tuple(start, len) if i < len => {
                Some(self.pool[(start + i) as usize])
            }
            Content::Record(start, len, _) if i < len => Some(self.fpool[(start + i) as usize].1),
            Content::Record(_, len, ext) if i == len => Some(ext),
            _ => None,
        }
    }

    /// The first child a type walk visits in node `r`: a record whose fields are all ground
    /// has variables only in its extension (walks skip its fields).
    pub(super) fn first_child(&self, r: u32) -> u32 {
        match self.content[r as usize] {
            Content::Record(_, len, _) if self.fields_ground[r as usize] => len,
            _ => 0,
        }
    }

    pub(super) fn fresh(&mut self, c: Content) -> u32 {
        let v = self.parent.len() as u32;
        self.parent.push(v);
        self.level.push(self.cur_level);
        self.content.push(c);
        self.mark.push(0);
        self.on_path.push(false);
        self.copy.push(NONE);
        self.copy_mark.push(0);
        self.ground.push(false);
        self.fields_ground.push(false);
        v
    }

    /// Starts an instantiation: no variable has a copy yet.
    pub(super) fn new_instance(&mut self) {
        self.copy_epoch += 1;
    }

    pub(super) fn set_copy(&mut self, r: u32, c: u32) {
        self.copy[r as usize] = c;
        self.copy_mark[r as usize] = self.copy_epoch;
    }

    pub(super) fn copy_of(&self, r: u32) -> Option<u32> {
        (self.copy_mark[r as usize] == self.copy_epoch).then(|| self.copy[r as usize])
    }

    /// Starts a new walk: every variable becomes unvisited.
    pub(super) fn new_walk(&mut self) {
        self.epoch += 1;
    }

    /// Marks `r` visited in the current walk; returns whether it already was.
    pub(super) fn visited(&mut self, r: u32) -> bool {
        let seen = self.mark[r as usize] == self.epoch;
        self.mark[r as usize] = self.epoch;
        seen
    }

    pub(super) fn find(&mut self, mut v: u32) -> u32 {
        while self.parent[v as usize] != v {
            let gp = self.parent[self.parent[v as usize] as usize];
            self.parent[v as usize] = gp;
            v = gp;
        }
        v
    }

    pub(super) fn poison(&mut self, v: u32) {
        let r = self.find(v);
        // A private node never has a ground parent (`adopt`): its class's own root is
        // poisoned; a shared ground type stays intact (other uses never see this failure).
        debug_assert!(v == r || !self.ground[r as usize], "a private node under a ground one");
        if !self.ground[r as usize] {
            self.content[r as usize] = Content::Error;
        }
    }
}
