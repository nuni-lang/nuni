//! The pattern matrix (Maranget, "Warnings for pattern matching", 2007): which rows of a
//! pattern group no value reaches first, whether the group is exhaustive, and the values it
//! misses, in Elm's order (`Nitpick/PatternMatches.hs` `isExhaustive`).
//!
//! A matrix is explored by specializing its first column: one child matrix per constructor
//! the column needs, every row placed in its children in one pass. Matrices wait on one
//! explicit stack and live in one arena in the same order, so the matrix being explored is
//! always the arena's last region (a `::` chain of 100,000 is that many matrices deep, and
//! no exploration recurses). Each row carries its origin, the group's row it came from.
//!
//! A row of anything in a column that lacks some constructor is reached through a present
//! constructor only if it is through a missing one (no other row matches a missing
//! constructor), so in the present constructors' matrices it is *irrelevant*: it is kept, as
//! it can still shadow later rows, but cannot be marked reached, and a matrix with no relevant
//! row is dropped (rustc's `rustc_pattern_analysis` does the same). Without this, the
//! exploration of a tuple of deep patterns multiplies its components' paths.

use nuni_ir::PatId;

use super::space::{Cell, Head, POISON, Space};

/// Why an exploration stopped.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// Two heads of one column belong to different families: an ill-typed group.
    Disagree,
    /// The work budget is spent.
    Budget,
}

/// What [`Matrix::reach`] finds.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Reach {
    /// The first row no value reaches (every value it matches, an earlier row matches).
    pub redundant: Option<usize>,
    /// Whether every value matches some row.
    pub exhaustive: bool,
}

/// A token of a missing value in preorder: a constructor, then its arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Token {
    /// Anything.
    Wild,
    /// A constructor.
    Ctor(Head),
}

/// A matrix on the stack: `rows` rows of an origin and `width` patterns, from `start` in the
/// arena; for witnesses, the value built so far (a node of `tokens`, or `NONE`).
#[derive(Clone, Copy)]
struct Frame {
    start: usize,
    rows: usize,
    width: usize,
    prefix: u32,
}

/// A child matrix to build: the constructor it specializes by (`None`: the rows whose head
/// is anything, the column removed), and its witness prefix.
#[derive(Clone, Copy)]
struct Kid {
    head: Option<Head>,
    prefix: u32,
}

const NONE: u32 = u32::MAX;

/// The scratch state of the explorations, reused across a module's pattern groups.
pub(super) struct Matrix {
    arena: Vec<Cell>,
    frames: Vec<Frame>,
    /// Per tag: the epoch it was last seen in, and then its kid.
    seen: Vec<(u32, u32)>,
    epoch: u32,
    /// The current column's constructor tags, in first-occurrence order.
    present: Vec<u32>,
    kids: Vec<Kid>,
    /// Per kid: its frame, and where its next row goes.
    built: Vec<(Frame, usize)>,
    /// Per kid, for a reach: the last row relevant in it (`usize::MAX`: none); and the kids by
    /// that row, last first.
    last: Vec<usize>,
    by_last: Vec<u32>,
    /// Per row, how many rows of anything come before it (and the count after the last).
    wild_before: Vec<u32>,
    args: Vec<Cell>,
    reached: Vec<bool>,
    /// The witness prefixes: a token and its parent.
    tokens: Vec<(Token, u32)>,
}

impl Matrix {
    pub(super) fn new(space: &Space<'_>) -> Matrix {
        Matrix {
            arena: Vec::new(),
            frames: Vec::new(),
            seen: vec![(0, 0); space.max_tags()],
            epoch: 0,
            present: Vec::new(),
            kids: Vec::new(),
            built: Vec::new(),
            last: Vec::new(),
            by_last: Vec::new(),
            wild_before: Vec::new(),
            args: Vec::new(),
            reached: Vec::new(),
            tokens: Vec::new(),
        }
    }

    /// Which rows of a group (`rows`, one pattern each, in order) are reached, and whether the
    /// group is exhaustive: one exploration of the rows and a final row of anything, whose
    /// reach means some value is missing. A row is reached when it is the first row of a
    /// matrix that has no columns left.
    pub(super) fn reach(
        &mut self,
        space: &Space<'_>,
        rows: &[PatId],
        budget: &mut u64,
    ) -> Result<Reach, Stop> {
        let n = rows.len();
        self.start(rows.iter().map(|&p| Cell::of(p)).chain([Cell::WILD]), budget)?;
        self.reached.clear();
        self.reached.resize(n + 1, false);
        while let Some(f) = self.frames.pop() {
            // No row after one of anything is reached here.
            let cut = self.first_wild_row(space, f);
            let rows = cut.map_or(f.rows, |r| r + 1);
            if !(0..rows).any(|r| self.origin(f, r).relevant()) {
                self.arena.truncate(f.start);
                continue;
            }
            if cut == Some(0) {
                let o = self.origin(f, 0).row() as usize;
                self.reached[o] = true;
                self.arena.truncate(f.start);
                continue;
            }
            let family = self.column(space, f, rows)?;
            self.kids.clear();
            let present = self.present.iter().map(|&tag| family.map(|family| Head { family, tag }));
            self.kids.extend(present.map(|head| Kid { head, prefix: NONE }));
            let complete = family.is_some_and(|x| {
                let fam = &space.families[x as usize];
                !fam.infinite && self.present.len() == fam.arity.len()
            });
            if !complete {
                self.kids.push(Kid { head: None, prefix: NONE });
            }
            self.split(space, f, rows, Some(!complete), budget)?;
        }
        Ok(Reach {
            redundant: self.reached[..n].iter().position(|&r| !r),
            exhaustive: !self.reached[n],
        })
    }

    /// Up to `cap` values no row matches, as Elm lists them: in a column with no
    /// constructor (anything or literals), anything; in one missing constructors, each of
    /// those with anything as arguments, in declaration order; else each constructor in turn.
    pub(super) fn witnesses(
        &mut self,
        space: &Space<'_>,
        rows: &[PatId],
        cap: usize,
        budget: &mut u64,
    ) -> Result<Vec<Vec<Token>>, Stop> {
        self.start(rows.iter().map(|&p| Cell::of(p)), budget)?;
        self.tokens.clear();
        let mut out = Vec::new();
        while let Some(f) = self.frames.pop() {
            if f.rows == 0 {
                let mut w = self.chain(f.prefix);
                w.extend(std::iter::repeat_n(Token::Wild, f.width));
                out.push(w);
                if out.len() == cap {
                    break;
                }
                self.arena.truncate(f.start);
                continue;
            }
            if self.first_wild_row(space, f).is_some() {
                // A row of anything matches every value left.
                self.arena.truncate(f.start);
                continue;
            }
            let family = self.column(space, f, f.rows)?;
            let finite = family.filter(|&x| !space.families[x as usize].infinite);
            self.kids.clear();
            match finite {
                None => {
                    let prefix = self.token(f.prefix, Token::Wild);
                    self.kids.push(Kid { head: None, prefix });
                }
                Some(x) => {
                    let size = space.families[x as usize].arity.len() as u32;
                    let heads = (0..size).map(|tag| Head { family: x, tag });
                    if self.present.len() as u32 == size {
                        for h in heads {
                            let prefix = self.token(f.prefix, Token::Ctor(h));
                            self.kids.push(Kid { head: Some(h), prefix });
                        }
                    } else {
                        // Each missing constructor pairs with every value of the same
                        // default matrix: more than `cap` of them are never needed.
                        let epoch = self.epoch;
                        for h in heads {
                            if self.kids.len() == cap {
                                break;
                            }
                            if self.seen[h.tag as usize].0 == epoch {
                                continue;
                            }
                            let mut prefix = self.token(f.prefix, Token::Ctor(h));
                            for _ in 0..space.arity(h) {
                                prefix = self.token(prefix, Token::Wild);
                            }
                            self.kids.push(Kid { head: None, prefix });
                        }
                    }
                }
            }
            // The first kid is explored first: last on the stack.
            self.kids.reverse();
            self.split(space, f, f.rows, None, budget)?;
        }
        self.arena.clear();
        self.frames.clear();
        Ok(out)
    }

    /// Starts an exploration of one column of `cells`.
    fn start(&mut self, cells: impl Iterator<Item = Cell>, budget: &mut u64) -> Result<(), Stop> {
        self.arena.clear();
        self.frames.clear();
        for (i, c) in cells.enumerate() {
            self.arena.extend([Cell::origin(i as u32, true), c]);
        }
        charge(budget, self.arena.len())?;
        self.frames.push(Frame { start: 0, rows: self.arena.len() / 2, width: 1, prefix: NONE });
        Ok(())
    }

    fn origin(&self, f: Frame, r: usize) -> Cell {
        self.arena[f.start + r * (f.width + 1)]
    }

    /// The first row of `f` whose patterns all match anything (a row of no patterns does).
    fn first_wild_row(&self, space: &Space<'_>, f: Frame) -> Option<usize> {
        let stride = f.width + 1;
        (0..f.rows).find(|&r| {
            let row = &self.arena[f.start + r * stride + 1..f.start + (r + 1) * stride];
            row.iter().all(|&c| space.head(c).is_none())
        })
    }

    /// The family of the first column of `f`'s first `rows` rows (`None`: all anything), its
    /// tags collected in `present` and marked in `seen` under a new epoch.
    fn column(&mut self, space: &Space<'_>, f: Frame, rows: usize) -> Result<Option<u32>, Stop> {
        self.epoch += 1;
        self.present.clear();
        let mut family = None;
        for r in 0..rows {
            let Some(h) = space.head(self.arena[f.start + r * (f.width + 1) + 1]) else {
                continue;
            };
            debug_assert_ne!(h.family, POISON, "a poisoned group is skipped before");
            if family.is_some_and(|x| x != h.family) {
                return Err(Stop::Disagree);
            }
            family = Some(h.family);
            if self.seen[h.tag as usize].0 != self.epoch {
                self.seen[h.tag as usize] = (self.epoch, 0);
                self.present.push(h.tag);
            }
        }
        Ok(family)
    }

    /// Replaces `f`, the arena's last region, by its kids (`self.kids`), pushed in order: a
    /// row whose first pattern is a kid's constructor goes into that kid, its arguments in
    /// front; a row of anything there goes into every kid, as many anythings in front as the
    /// kid's constructor takes; other rows go nowhere. Only `f`'s first `rows` rows count.
    ///
    /// For a reach (`demote` given), a row of anything is irrelevant in a constructor's kid
    /// when `demote` (a default kid decides its reach), and a kid gets its rows only up to its
    /// last relevant one: a row after it is never reached there and shadows no relevant row,
    /// so it is not copied (without this, n present constructors and w rows of anything cost
    /// n·w cells; M5 guard). Witnesses (`None`) need every row.
    fn split(
        &mut self,
        space: &Space<'_>,
        f: Frame,
        rows: usize,
        demote: Option<bool>,
        budget: &mut u64,
    ) -> Result<(), Stop> {
        let stride = f.width + 1;
        let kid_width = |k: &Kid| f.width - 1 + k.head.map_or(0, |h| space.arity(h) as usize);
        self.epoch += 1;
        let epoch = self.epoch;
        for (i, k) in self.kids.iter().enumerate() {
            if let Some(h) = k.head {
                self.seen[h.tag as usize] = (epoch, i as u32);
            }
        }
        // Where each row goes (`Some(kid)`, or `None` for every kid), and for a reach each
        // kid's last relevant row.
        let kid_of = |c: Cell, seen: &[(u32, u32)]| -> Option<Option<usize>> {
            match space.head(c) {
                Some(h) if seen[h.tag as usize].0 == epoch => {
                    Some(Some(seen[h.tag as usize].1 as usize))
                }
                Some(_) => None,
                None => Some(None),
            }
        };
        const NO_ROW: usize = usize::MAX;
        self.last.clear();
        self.last.resize(self.kids.len(), if demote.is_some() { NO_ROW } else { rows });
        self.wild_before.clear();
        let mut wild = 0u32;
        if let Some(demote) = demote {
            // A row of anything's last relevant row, in a constructor's kid and in the default.
            let (mut wild_ctor, mut wild_default) = (NO_ROW, NO_ROW);
            for r in 0..rows {
                self.wild_before.push(wild);
                let row = f.start + r * stride;
                let relevant = self.arena[row].relevant();
                match kid_of(self.arena[row + 1], &self.seen) {
                    Some(Some(i)) if relevant => self.last[i] = r,
                    Some(None) => {
                        wild += 1;
                        if relevant {
                            wild_default = r;
                            if !demote {
                                wild_ctor = r;
                            }
                        }
                    }
                    _ => {}
                }
            }
            for (i, k) in self.kids.iter().enumerate() {
                let w = if k.head.is_some() { wild_ctor } else { wild_default };
                let l = &mut self.last[i];
                *l = if *l == NO_ROW {
                    w
                } else if w == NO_ROW {
                    *l
                } else {
                    (*l).max(w)
                };
            }
        } else {
            for r in 0..rows {
                self.wild_before.push(wild);
                if matches!(kid_of(self.arena[f.start + r * stride + 1], &self.seen), Some(None)) {
                    wild += 1;
                }
            }
        }
        self.wild_before.push(wild);
        // Each kid's rows: its constructor's up to its last row, and the rows of anything up
        // to it.
        self.built.clear();
        for (i, k) in self.kids.iter().enumerate() {
            let last = self.last[i];
            let rows_of_anything =
                if last == NO_ROW { 0 } else { self.wild_before[(last + 1).min(rows)] as usize };
            let frame =
                Frame { start: 0, rows: rows_of_anything, width: kid_width(k), prefix: k.prefix };
            self.built.push((frame, 0));
        }
        for r in 0..rows {
            if let Some(Some(i)) = kid_of(self.arena[f.start + r * stride + 1], &self.seen)
                && self.last[i] != NO_ROW
                && r <= self.last[i]
            {
                self.built[i].0.rows += 1;
            }
        }
        // The kids by their last row, last first: a row of anything goes to a prefix of them.
        self.by_last.clear();
        self.by_last
            .extend((0..self.kids.len() as u32).filter(|&i| self.last[i as usize] != NO_ROW));
        let last = &self.last;
        self.by_last.sort_unstable_by_key(|&i| std::cmp::Reverse(last[i as usize]));
        // Lay the kids out after `f`.
        let base = self.arena.len();
        let mut end = base;
        for (frame, at) in &mut self.built {
            frame.start = end;
            *at = end;
            end += frame.rows * (frame.width + 1);
        }
        charge(budget, end - base)?;
        self.arena.resize(end, Cell::WILD);
        for r in 0..rows {
            let row = f.start + r * stride;
            let (origin, first) = (self.arena[row], self.arena[row + 1]);
            let rest = row + 2..row + stride;
            match kid_of(first, &self.seen) {
                Some(Some(i)) => {
                    if self.last[i] == NO_ROW || r > self.last[i] {
                        continue;
                    }
                    self.args.clear();
                    space.args(first, &mut self.args);
                    let at = self.built[i].1;
                    self.arena[at] = origin;
                    self.arena[at + 1..at + 1 + self.args.len()].copy_from_slice(&self.args);
                    let to = at + 1 + self.args.len();
                    self.arena.copy_within(rest.clone(), to);
                    self.built[i].1 = to + rest.len();
                }
                None => {}
                Some(None) => {
                    for k in 0..self.by_last.len() {
                        let i = self.by_last[k] as usize;
                        if self.last[i] < r {
                            break;
                        }
                        let at = self.built[i].1;
                        let head = self.kids[i].head;
                        let lead = head.map_or(0, |h| space.arity(h) as usize);
                        let relevant =
                            origin.relevant() && !(demote == Some(true) && head.is_some());
                        self.arena[at] = Cell::origin(origin.row(), relevant);
                        self.arena[at + 1..at + 1 + lead].fill(Cell::WILD);
                        self.arena.copy_within(rest.clone(), at + 1 + lead);
                        self.built[i].1 = at + 1 + lead + rest.len();
                    }
                }
            }
        }
        // Drop `f`: move its kids down over it.
        let drop = base - f.start;
        self.arena.copy_within(base.., f.start);
        self.arena.truncate(end - drop);
        for &(frame, _) in &self.built {
            self.frames.push(Frame { start: frame.start - drop, ..frame });
        }
        Ok(())
    }

    fn token(&mut self, parent: u32, t: Token) -> u32 {
        self.tokens.push((t, parent));
        self.tokens.len() as u32 - 1
    }

    /// The tokens from the root to `node`.
    fn chain(&self, mut node: u32) -> Vec<Token> {
        let mut out = Vec::new();
        while node != NONE {
            let (t, parent) = self.tokens[node as usize];
            out.push(t);
            node = parent;
        }
        out.reverse();
        out
    }
}

/// Spends `n` units of work.
fn charge(budget: &mut u64, n: usize) -> Result<(), Stop> {
    *budget = budget.checked_sub(n as u64).ok_or(Stop::Budget)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    //! The one exploration against the textbook (Maranget's `U`, one row at a time, over
    //! pattern trees), on random well-typed matrices over `()`, `Int`, `String`, pairs, lists
    //! and a recursive union `T = A | B Int | C T T`: the same first redundant row, the same
    //! exhaustiveness, and every witness a value no row matches.

    use nuni_base::ByteRange;
    use nuni_base::hash::FxHashMap as HashMap;
    use nuni_base::{Interner, ModuleId};
    use nuni_ir::{
        AnnKind, CtorDecl, GlobalRef, Hir, ItemKind, ItemRef, PatKind, PatLit, UnionDecl,
        Visibility,
    };

    use super::*;
    use crate::patterns::space;

    #[derive(Clone, Copy, Debug)]
    enum Ty {
        Unit,
        Int,
        Str,
        Pair(&'static Ty, &'static Ty),
        List(&'static Ty),
        T,
    }

    const TYS: [Ty; 6] =
        [Ty::Unit, Ty::Int, Ty::Str, Ty::Pair(&Ty::T, &Ty::Int), Ty::List(&Ty::T), Ty::T];

    #[derive(Clone, Debug, PartialEq)]
    enum P {
        Wild,
        Unit,
        Int(i64),
        Str(u32),
        Pair(Box<P>, Box<P>),
        /// A list pattern `[…]`; the textbook reads it as `::` and `[]`.
        List(Vec<P>),
        Nil,
        Cons(Box<P>, Box<P>),
        A,
        B(Box<P>),
        C(Box<P>, Box<P>),
    }

    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    fn generate(rng: &mut Rng, ty: Ty, depth: u32) -> P {
        if depth == 0 || rng.below(4) == 0 {
            return P::Wild;
        }
        let sub = |rng: &mut Rng, t| Box::new(generate(rng, t, depth - 1));
        match ty {
            Ty::Unit => P::Unit,
            Ty::Int => P::Int(rng.below(3) as i64),
            Ty::Str => P::Str(rng.below(2) as u32),
            Ty::Pair(a, b) => P::Pair(sub(rng, *a), sub(rng, *b)),
            Ty::List(t) => match rng.below(3) {
                0 => P::Nil,
                1 => P::Cons(sub(rng, *t), sub(rng, Ty::List(t))),
                _ => P::List((0..rng.below(3)).map(|_| *sub(rng, *t)).collect()),
            },
            Ty::T => match rng.below(3) {
                0 => P::A,
                1 => P::B(sub(rng, Ty::Int)),
                _ => P::C(sub(rng, Ty::T), sub(rng, Ty::T)),
            },
        }
    }

    impl P {
        /// The textbook's view: a list pattern as `::` and `[]`.
        fn norm(&self) -> P {
            match self {
                P::List(xs) => {
                    xs.iter().rev().fold(P::Nil, |tl, x| P::Cons(Box::new(x.norm()), Box::new(tl)))
                }
                p => p.clone(),
            }
        }

        /// The constructor `self` is, and its arguments, or `None` for anything.
        fn ctor(&self) -> Option<(u32, Vec<P>)> {
            let b = |p: &P| p.clone();
            match self.norm() {
                P::Wild => None,
                P::Unit => Some((0, vec![])),
                P::Int(v) => Some((100 + v as u32, vec![])),
                P::Str(s) => Some((200 + s, vec![])),
                P::Pair(a, c) => Some((0, vec![b(&a), b(&c)])),
                P::Nil => Some((0, vec![])),
                P::Cons(h, t) => Some((1, vec![b(&h), b(&t)])),
                P::A => Some((0, vec![])),
                P::B(x) => Some((1, vec![b(&x)])),
                P::C(x, y) => Some((2, vec![b(&x), b(&y)])),
                P::List(_) => unreachable!("normalized"),
            }
        }
    }

    /// A type's constructors and their argument types, or `None` for a literal kind.
    fn signature(ty: Ty) -> Option<Vec<Vec<Ty>>> {
        match ty {
            Ty::Unit => Some(vec![vec![]]),
            Ty::Int | Ty::Str => None,
            Ty::Pair(a, b) => Some(vec![vec![*a, *b]]),
            Ty::List(t) => Some(vec![vec![], vec![*t, Ty::List(t)]]),
            Ty::T => Some(vec![vec![], vec![Ty::Int], vec![Ty::T, Ty::T]]),
        }
    }

    /// Maranget's `U(rows, q)`: whether some value matches `q` and no row.
    fn useful(rows: &[Vec<P>], q: &[P], tys: &[Ty]) -> bool {
        let Some(first) = q.first() else { return rows.is_empty() };
        let specialize = |c: u32, arity: usize, row: &[P]| -> Option<Vec<P>> {
            let mut out = match row[0].ctor() {
                Some((d, args)) if d == c => args,
                Some(_) => return None,
                None => vec![P::Wild; arity],
            };
            out.extend_from_slice(&row[1..]);
            Some(out)
        };
        let arg_tys = |c: u32| -> Vec<Ty> {
            signature(tys[0]).map(|s| s[c as usize].clone()).unwrap_or_default()
        };
        let go = |c: u32, arity: usize, q: &[P]| {
            let rows: Vec<Vec<P>> = rows.iter().filter_map(|r| specialize(c, arity, r)).collect();
            let q = specialize(c, arity, q).expect("q matches c");
            let tys: Vec<Ty> = arg_tys(c).into_iter().chain(tys[1..].iter().copied()).collect();
            useful(&rows, &q, &tys)
        };
        if let Some((c, args)) = first.ctor() {
            return go(c, args.len(), q);
        }
        let seen: Vec<u32> = rows.iter().filter_map(|r| r[0].ctor().map(|(c, _)| c)).collect();
        match signature(tys[0]) {
            Some(sig) if (0..sig.len() as u32).all(|c| seen.contains(&c)) => {
                (0..sig.len()).any(|c| go(c as u32, sig[c].len(), q))
            }
            _ => {
                let rows: Vec<Vec<P>> = rows
                    .iter()
                    .filter(|r| r[0].ctor().is_none())
                    .map(|r| r[1..].to_vec())
                    .collect();
                useful(&rows, &q[1..], &tys[1..])
            }
        }
    }

    /// A HIR holding union `T` and the patterns pushed into it.
    struct Builder {
        hir: Hir,
    }

    impl Builder {
        fn new(interner: &mut Interner) -> Builder {
            let mut hir = Hir::default();
            for s in ["a", "b"] {
                hir.literal_bytes.extend_from_slice(s.as_bytes());
                hir.literal_ends.push(hir.literal_bytes.len() as u32);
            }
            let var = hir.anns.push(AnnKind::Var(interner.intern("x")));
            hir.ann_span.push(ByteRange::default());
            let mut ctor = |name: &str, arity: u32| {
                let args = hir.push_extra(std::iter::repeat_n(var.0, arity as usize));
                CtorDecl { name: interner.intern(name), name_span: ByteRange::default(), args }
            };
            let ctors = vec![ctor("A", 0), ctor("B", 1), ctor("C", 2)];
            hir.unions.push(UnionDecl {
                name: interner.intern("T"),
                name_span: ByteRange::default(),
                params: Vec::new(),
                ctors,
                visibility: Visibility::Open,
            });
            Builder { hir }
        }

        fn push(&mut self, k: PatKind) -> PatId {
            self.hir.pat_span.push(ByteRange::default());
            self.hir.pats.push(k)
        }

        fn pat(&mut self, p: &P) -> PatId {
            let k = match p {
                P::Wild => PatKind::Anything,
                P::Unit => PatKind::Unit,
                P::Int(v) => PatKind::Literal(PatLit::Int(*v)),
                P::Str(s) => PatKind::Literal(PatLit::Str(*s)),
                P::Pair(a, b) => {
                    let ids = [self.pat(a), self.pat(b)];
                    PatKind::Tuple(self.hir.push_extra(ids.map(|i| i.0)))
                }
                P::List(xs) => {
                    let ids: Vec<u32> = xs.iter().map(|x| self.pat(x).0).collect();
                    PatKind::List(self.hir.push_extra(ids))
                }
                P::Nil => PatKind::List(self.hir.push_extra([])),
                P::Cons(h, t) => PatKind::Cons(self.pat(h), self.pat(t)),
                P::A | P::B(_) | P::C(..) => {
                    let (tag, args) = p.ctor().expect("a constructor");
                    let ids: Vec<u32> = args.iter().map(|x| self.pat(x).0).collect();
                    let head = self.hir.heads.len() as u32;
                    let item = ItemRef::new(ItemKind::Ctor, tag);
                    self.hir.heads.push(GlobalRef { module: ModuleId(0), item });
                    PatKind::Ctor { head, args: self.hir.push_extra(ids) }
                }
            };
            self.push(k)
        }
    }

    /// A witness as a pattern tree of type `ty`, read from its preorder tokens.
    fn tree(tokens: &mut std::slice::Iter<'_, Token>, ty: Ty) -> P {
        let Token::Ctor(h) = *tokens.next().expect("a token") else { return P::Wild };
        let mut sub = |t| Box::new(tree(tokens, t));
        match (ty, h.family, h.tag) {
            (Ty::Unit, space::UNIT, 0) => P::Unit,
            (Ty::Pair(a, b), space::PAIR, 0) => P::Pair(sub(*a), sub(*b)),
            (Ty::List(_), space::LIST, 0) => P::Nil,
            (Ty::List(t), space::LIST, 1) => P::Cons(sub(*t), sub(Ty::List(t))),
            (Ty::T, _, 0) => P::A,
            (Ty::T, _, 1) => P::B(sub(Ty::Int)),
            (Ty::T, _, 2) => P::C(sub(Ty::T), sub(Ty::T)),
            other => panic!("a witness token of the wrong type: {other:?}"),
        }
    }

    #[test]
    fn the_one_exploration_agrees_with_the_textbook() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let (mut redundant, mut missing) = (0, 0);
        for _ in 0..3000 {
            let ty = TYS[rng.below(TYS.len())];
            let rows: Vec<P> = (0..1 + rng.below(6)).map(|_| generate(&mut rng, ty, 4)).collect();
            let mut interner = Interner::new();
            let mut b = Builder::new(&mut interner);
            let ids: Vec<PatId> = rows.iter().map(|p| b.pat(p)).collect();
            let space = Space::new(&b.hir, &interner, &HashMap::default());
            let mut m = Matrix::new(&space);
            let mut budget = u64::MAX;
            let got = m.reach(&space, &ids, &mut budget).expect("well-typed");
            let col = |ps: &[P]| ps.iter().map(|p| vec![p.clone()]).collect::<Vec<_>>();
            let want_redundant =
                (0..rows.len()).find(|&i| !useful(&col(&rows[..i]), &rows[i..=i], &[ty]));
            let want_exhaustive = !useful(&col(&rows), &[P::Wild], &[ty]);
            assert_eq!(
                got,
                Reach { redundant: want_redundant, exhaustive: want_exhaustive },
                "{rows:?}"
            );
            redundant += usize::from(want_redundant.is_some());
            let ws = m.witnesses(&space, &ids, 6, &mut budget).expect("well-typed");
            assert_eq!(ws.is_empty(), want_exhaustive, "{rows:?}: {ws:?}");
            missing += usize::from(!ws.is_empty());
            for w in &ws {
                let p = tree(&mut w.iter(), ty);
                assert!(
                    useful(&col(&rows), std::slice::from_ref(&p), &[ty]),
                    "{rows:?}: {p:?} is matched"
                );
            }
        }
        // Both answers are exercised.
        assert!(redundant > 300 && missing > 300, "{redundant} redundant, {missing} missing");
    }
}
