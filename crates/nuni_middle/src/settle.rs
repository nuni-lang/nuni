//! Leaves out references that nothing needs, over counted Low. A variable given a reference by a
//! `dup` and dropped again, with nothing that consumes it in between, did without it if it was
//! kept alive by what it was read from: neither is needed then. A `dup` before a `switch` some
//! arms of which drop the variable goes to the arms, and is left out of those.
//!
//! [`crate::perceus()`] gives a field a reference where it is read if any way on from there keeps
//! it, as a `drop` of the object can cancel that out ([`crate::reuse()`]). What did not cancel is
//! left for here, so this comes last.
//!
//! A `dup` goes past a statement that consumes neither the variable nor what it was read from, or
//! what that was, and so on. Which of those holds the reference it lives by does not matter then,
//! nor who else holds the object: what is held through another object is never changed in place.

use nuni_base::{Idx, Range};
use nuni_low::{Atom, BlockId, End, Func, Low, Op, Stmt, VarId};

/// How many switches a `dup` is looked ahead for.
const DEPTH: usize = 6;

/// Leaves out what `low`'s counts can do without. Debug builds check the result (B-I3, B-I6).
pub fn settle(low: &mut Low) {
    let borrows: Vec<Vec<bool>> = low.funcs.iter().map(|f| f.borrowed.clone()).collect();
    for f in low.funcs.iter_mut() {
        Settler::new(f, &borrows).run();
    }
    #[cfg(debug_assertions)]
    if let Err(e) = nuni_low::check_ownership(low) {
        panic!("settle broke B-I3 or B-I6: {:?}", &e[..e.len().min(3)]);
    }
}

struct Settler<'a> {
    f: &'a mut Func,
    /// Which parameters each function borrows.
    borrows: &'a [Vec<bool>],
    /// What each variable was read from, if it borrows.
    from: Vec<Option<VarId>>,
    /// Each block's statements, but those left out.
    stmts: Vec<Vec<Option<Stmt>>>,
    /// The references given as each block starts.
    first: Vec<Vec<VarId>>,
    /// How many ways there are into each block.
    ways: Vec<usize>,
}

/// What a `dup` moved down meets.
enum Meets {
    /// A drop of the variable, at this place.
    Drop(usize),
    /// The block's switch.
    Switch,
    /// Something it cannot pass.
    End,
}

impl<'a> Settler<'a> {
    fn new(f: &'a mut Func, borrows: &'a [Vec<bool>]) -> Settler<'a> {
        let mut from = vec![None; f.vars.len()];
        for s in &f.stmts {
            if let Stmt::Let { var, op } = *s
                && let Op::Field(Atom::Var(of), _)
                | Op::Item { block: Atom::Var(of), .. }
                | Op::Next(_, Atom::Var(of), _)
                | Op::Seek(Atom::Var(of), ..) = op
            {
                from[var.index()] = Some(of);
            }
        }
        let blocks = (0..f.blocks.len()).map(BlockId::from_usize);
        let mut ways = vec![0; f.blocks.len()];
        blocks.clone().for_each(|b| f.successors(b).for_each(|to| ways[to.index()] += 1));
        let stmts = blocks.map(|b| f.stmts(b).iter().copied().map(Some).collect()).collect();
        let first = vec![Vec::new(); f.blocks.len()];
        Settler { f, borrows, from, stmts, first, ways }
    }

    /// Goes through the `dup`s in the order they come in: what a variable was read from is settled
    /// before the variable.
    fn run(mut self) {
        for b in self.f.forward().expect("B-I3: control loops only through the entry") {
            for i in 0..self.stmts[b.index()].len() {
                if let Some(Stmt::Dup(v)) = self.stmts[b.index()][i]
                    && self.settle(b, i + 1, v)
                {
                    self.stmts[b.index()][i] = None;
                }
            }
        }
        self.rebuild();
    }

    /// Makes up for a `dup` of `v` left out before statement `i` of block `b`; whether that is worth
    /// it. If not, nothing is changed.
    fn settle(&mut self, b: BlockId, i: usize, v: VarId) -> bool {
        match self.meets(b, i, v) {
            Meets::Drop(at) => self.stmts[b.index()][at] = None,
            Meets::Switch if self.gains(b, v, DEPTH) => {
                let arms: Vec<BlockId> = self.f.successors(b).collect();
                for arm in arms {
                    if !self.settle(arm, 0, v) {
                        self.first[arm.index()].push(v);
                    }
                }
            }
            Meets::Switch | Meets::End => return false,
        }
        true
    }

    /// Whether some arm of `b`'s switch, or of one it leads to, drops `v`, and no other way leads to
    /// the arms.
    fn gains(&self, b: BlockId, v: VarId, depth: usize) -> bool {
        depth > 0
            && self.f.successors(b).all(|arm| self.ways[arm.index()] == 1)
            && self.f.successors(b).any(|arm| match self.meets(arm, 0, v) {
                Meets::Drop(_) => true,
                Meets::Switch => self.gains(arm, v, depth - 1),
                Meets::End => false,
            })
    }

    fn meets(&self, b: BlockId, i: usize, v: VarId) -> Meets {
        for (at, s) in self.stmts[b.index()].iter().enumerate().skip(i) {
            match *s {
                Some(Stmt::Drop(w)) if w == v => return Meets::Drop(at),
                Some(s) if self.stops(s, v) => return Meets::End,
                _ => {}
            }
        }
        if matches!(self.f.blocks[b].end, End::Switch { .. }) { Meets::Switch } else { Meets::End }
    }

    /// Whether `s` consumes `v` or what it was read from, or asks whether anyone else holds it.
    fn stops(&self, s: Stmt, v: VarId) -> bool {
        let holds = |w: VarId| std::iter::successors(Some(v), |v| self.from[v.index()]).any(|x| x == w);
        let atom = |a: Atom| matches!(a, Atom::Var(w) if holds(w));
        let any = |args: Range<Atom>| self.f.atoms(args).iter().any(|&a| atom(a));
        match s {
            Stmt::Dup(_) | Stmt::Free(_) => false,
            Stmt::Drop(w) | Stmt::Pass { block: w, .. } => holds(w),
            Stmt::Store { value, .. } => atom(value),
            Stmt::Let { op, .. } => match op {
                Op::Call(g, args) => {
                    let owns = |(i, &a): (usize, &Atom)| !self.borrows[g.index()].get(i).is_some_and(|&b| b) && atom(a);
                    self.f.atoms(args).iter().enumerate().any(owns)
                }
                Op::Prim(p, args) => p.consumes() && any(args),
                Op::Apply(func, args) => atom(func) || any(args),
                Op::Take(of, _) => holds(of),
                Op::Sole(of) => atom(of),
                Op::Reuse { fields, .. } => any(fields),
                Op::Closure(_, args)
                | Op::Con(_, args)
                | Op::Cons(_, args)
                | Op::Add(_, args)
                | Op::Built(args)
                | Op::Set(_, args)
                | Op::Push(_, args)
                | Op::Append(_, args) => any(args),
                // A list written in place.
                Op::Lend(..) | Op::More(..) | Op::Out { .. } | Op::Put(..) | Op::Cut(_) => true,
                Op::Field(..) | Op::Tag(..) | Op::Item { .. } | Op::Next(..) | Op::After(..) | Op::Seek(..) => false,
                Op::Result(..) | Op::Root | Op::Filled(_) | Op::Slot(..) | Op::Global(_) | Op::Fail => false,
            },
        }
    }

    fn rebuild(self) {
        let Settler { f, stmts: old, first, .. } = self;
        let mut stmts = Vec::with_capacity(f.stmts.len());
        // Where each statement of each block, and its end, now is.
        let mut places: Vec<Vec<u32>> = Vec::with_capacity(old.len());
        for ((block, old), first) in f.blocks.iter_mut().zip(old).zip(first) {
            let start = stmts.len();
            stmts.extend(first.into_iter().map(Stmt::Dup));
            let mut place = Vec::with_capacity(old.len() + 1);
            for s in old {
                place.push((stmts.len() - start) as u32);
                stmts.extend(s);
            }
            place.push((stmts.len() - start) as u32);
            places.push(place);
            block.stmts = Range::since(start, &stmts);
        }
        for block in f.blocks.iter_mut() {
            if let Some((p, k)) = &mut block.scope {
                *k = places[p.index()][*k as usize];
            }
        }
        f.stmts = stmts;
    }
}
