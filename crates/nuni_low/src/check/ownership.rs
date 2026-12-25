//! The ownership checker (B-I6, `language.md`, *Low IR and Perceus*): on every path through a
//! function, each reference a pointer-like variable owns is consumed or dropped exactly once,
//! and nothing is read after its last reference is gone.
//!
//! A path holds a count per variable: the references it owns. A parameter and the value of an
//! operation that makes one own a reference; the value of a `Field` or a `Global` owns none, but
//! borrows from its source, the object read or static data, and stays readable while that
//! source is: while the source owns a reference or is itself readable. `dup` adds a reference to
//! a readable variable; a consuming use or a `drop` gives one up, and needs one; a borrowing use
//! needs the variable readable. A return and a self tail call end the path: every count must be zero
//! there. A take consumes its object and gives each field it keeps a reference; its
//! token owns one, and only a reuse or a free, which consume it, may use it. A jump carries the counts to its target, and every jump to a block must carry
//! the same; a switch hands them to each arm.
//!
//! Blocks are checked in [`Func::forward`]'s order, so a block's counts are known from each way
//! into it before it is walked; a path's counts hold only the variables that own a reference, so
//! a switch copies little. Only Low that passes [`check`] (B-I3) is checked.

use nuni_base::{Idx, Range};
use nuni_base::hash::FxHashMap as HashMap;
use nuni_core::Layout;

use super::{LowError, check};
use crate::ir::{Atom, BlockId, End, Func, FuncId, Low, Op, Stmt, VarId};

/// Checks `low` (B-I3, then B-I6).
pub fn check_ownership(low: &Low) -> Result<(), Vec<LowError>> {
    check(low)?;
    let mut errors = Vec::new();
    for (id, f) in low.funcs.iter_enumerated() {
        Owners::new(low, id, f, &mut errors).func();
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// What a variable's binding gives it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Binding {
    /// A scalar: never counted.
    Scalar,
    /// A reference of its own.
    Owned,
    /// None, but a borrow from a variable's object or, if none, from static data.
    Borrowed(Option<VarId>),
}

/// The references a path owns, by variable; a variable owning none is absent.
type Counts = HashMap<VarId, u32>;

/// Checks one function.
struct Owners<'a> {
    id: FuncId,
    f: &'a Func,
    low: &'a Low,
    bindings: Vec<Binding>,
    /// Whether each variable is a token.
    tokens: Vec<bool>,
    /// The place of each variable read from an object: its slot, or, for what follows a list's
    /// element, one past the element's pointers.
    slots: Vec<u32>,
    errors: &'a mut Vec<LowError>,
}

impl<'a> Owners<'a> {
    fn new(low: &'a Low, id: FuncId, f: &'a Func, errors: &'a mut Vec<LowError>) -> Self {
        let mut bindings: Vec<Binding> = f
            .vars
            .iter()
            .map(|v| match low.layouts[v.layout] {
                Layout::Ptr => Binding::Owned,
                Layout::Int | Layout::Float | Layout::Slot => Binding::Scalar,
            })
            .collect();
        for (i, &p) in f.params(BlockId::ENTRY).iter().enumerate() {
            if f.borrows(i) && bindings[p.index()] == Binding::Owned {
                bindings[p.index()] = Binding::Borrowed(None);
            }
        }
        let mut slots = vec![0; f.vars.len()];
        for &s in &f.stmts {
            if let Stmt::Let { var, op } = s {
                slots[var.index()] = match op {
                    Op::Field(_, place) => place.slot,
                    Op::Item { slot, .. } => slot,
                    Op::Next(cell, ..) => cell.pointers,
                    _ => continue,
                };
            }
        }
        let mut tokens = vec![false; f.vars.len()];
        for &p in f.params(BlockId::ENTRY).iter().rev().take(f.tokens as usize) {
            tokens[p.index()] = true;
        }
        for &s in &f.stmts {
            if let Stmt::Let { var, op: Op::Take(..) } = s {
                tokens[var.index()] = true;
            }
            let source = match s {
                Stmt::Let { var, op: Op::Field(Atom::Var(v), _) } => (var, Some(v)),
                Stmt::Let { var, op: Op::Item { block: Atom::Var(v), .. } | Op::Next(_, Atom::Var(v), _) | Op::Seek(Atom::Var(v), ..) } => {
                    (var, Some(v))
                }
                Stmt::Let { var, op: Op::Field(..) | Op::Item { .. } | Op::Next(..) | Op::Seek(..) | Op::Global(_) } => {
                    (var, None)
                }
                _ => continue,
            };
            let (var, source) = source;
            if bindings[var.index()] == Binding::Owned {
                bindings[var.index()] = Binding::Borrowed(source);
            }
        }
        Owners { id, f, low, bindings, tokens, slots, errors }
    }

    fn error(&mut self, b: BlockId, message: String) {
        self.errors.push(LowError { at: Some((self.id, b)), message });
    }

    fn counted(&self, v: VarId) -> bool {
        self.bindings[v.index()] != Binding::Scalar
    }

    fn func(&mut self) {
        let f = self.f;
        let order = f.forward().expect("B-I3: control loops only through the entry");
        let mut into: Vec<Option<Counts>> = vec![None; f.blocks.len()];
        into[BlockId::ENTRY.index()] = Some(Counts::default());
        for b in order {
            // A block no path reaches has no counts to check.
            let Some(mut counts) = into[b.index()].take() else { continue };
            for &p in f.params(b) {
                if self.bindings[p.index()] == Binding::Owned {
                    counts.insert(p, 1);
                }
            }
            for &s in f.stmts(b) {
                self.stmt(b, s, &mut counts);
            }
            match f.blocks[b].end {
                End::Return(a) => {
                    self.consume_atoms(b, f.atoms(a), &mut counts);
                    self.end_path(b, counts);
                }
                End::Jump(BlockId::ENTRY, args) => {
                    let borrowed = self.pass(b, f, args, &mut counts);
                    // What the next turn of the loop borrows no one here can be left owning.
                    for a in borrowed {
                        self.read_atom(b, a, &Counts::default());
                    }
                    self.end_path(b, counts);
                }
                End::Jump(to, args) => {
                    self.consume_atoms(b, f.atoms(args), &mut counts);
                    self.arrive(b, to, counts, &mut into);
                }
                End::Switch { .. } => {
                    let arms: Vec<BlockId> = f.successors(b).collect();
                    for to in arms {
                        self.arrive(b, to, counts.clone(), &mut into);
                    }
                }
            }
        }
    }

    /// Checks statement `s` of block `b`.
    fn stmt(&mut self, b: BlockId, s: Stmt, counts: &mut Counts) {
        let f = self.f;
        match s {
            Stmt::Dup(v) => {
                self.object(b, v);
                self.read(b, v, counts, "duplicated");
                *counts.entry(v).or_default() += 1;
            }
            Stmt::Drop(v) => {
                self.object(b, v);
                self.consume(b, v, counts, "dropped")
            }
            Stmt::Free(v) => self.token(b, v, counts, "freed"),
            Stmt::Store { value, .. } => self.consume_atoms(b, &[value], counts),
            Stmt::Pass { block, kept, .. } => {
                self.consume_atoms(b, &[Atom::Var(block)], counts);
                self.take(b, block, f.atoms(kept), counts);
            }
            Stmt::Let { var, op } => {
                match op {
                    Op::Take(of, fields) => {
                        self.consume_atoms(b, &[Atom::Var(of)], counts);
                        self.take(b, of, f.atoms(fields), counts);
                    }
                    Op::Reuse { token, fields, .. } => {
                        self.token(b, token, counts, "reused");
                        self.consume_atoms(b, f.atoms(fields), counts);
                    }
                    Op::Call(g, args) => {
                        let callee = &self.low.funcs[g];
                        for a in self.pass(b, callee, args, counts) {
                            self.read_atom(b, a, counts);
                        }
                    }
                    Op::Closure(_, args) | Op::Con(_, args) | Op::Cons(_, args) | Op::Add(_, args) | Op::Built(args) | Op::Cut(args) | Op::Set(_, args) | Op::Push(_, args) | Op::Append(_, args) => {
                        self.consume_atoms(b, f.atoms(args), counts)
                    }
                    Op::Apply(func, args) => {
                        self.consume_atoms(b, &[func], counts);
                        self.consume_atoms(b, f.atoms(args), counts);
                    }
                    Op::Prim(p, args) if p.consumes() => {
                        self.consume_atoms(b, f.atoms(args), counts)
                    }
                    Op::Prim(_, args) => {
                        for &a in f.atoms(args) {
                            self.read_atom(b, a, counts);
                        }
                    }
                    Op::Field(of, _) | Op::Tag(of, _) | Op::Sole(of) => self.read_atom(b, of, counts),
                    Op::Item { block: of, .. }
                    | Op::Out { block: of, .. }
                    | Op::Next(_, of, _)
                    | Op::After(of, _)
                    | Op::Seek(of, ..)
                    | Op::Lend(of, _)
                    | Op::More(of, _) => self.read_atom(b, of, counts),
                    Op::Put(_, args) => {
                        let args = f.atoms(args);
                        self.read_atom(b, args[0], counts);
                        self.consume_atoms(b, &args[1..], counts);
                    }
                    Op::Slot(of, _) => self.read(b, of, counts, "addressed"),
                    Op::Global(_) | Op::Result(..) | Op::Root | Op::Filled(_) | Op::Fail => {}
                }
                if self.bindings[var.index()] == Binding::Owned {
                    counts.insert(var, 1);
                }
            }
        }
    }

    /// What `of`, consumed, gives: each of `kept`, by slot, borrows from it, and gets a reference.
    fn take(&mut self, b: BlockId, of: VarId, kept: &[Atom], counts: &mut Counts) {
        for (&a, slot) in kept.iter().zip(0..) {
            if let Atom::Var(v) = a {
                if self.bindings[v.index()] != Binding::Borrowed(Some(of)) || self.slots[v.index()] != slot {
                    self.error(b, format!("{v:?} is taken from {of:?}, not its field"));
                }
                *counts.entry(v).or_default() += 1;
            }
        }
    }

    /// Whether `v` may be read on a path holding `counts`: it owns a reference, or borrows from
    /// static data or from a variable that may be read.
    fn readable(&self, mut v: VarId, counts: &Counts) -> bool {
        loop {
            if counts.contains_key(&v) {
                return true;
            }
            match self.bindings[v.index()] {
                Binding::Scalar => return true,
                Binding::Owned => return false,
                Binding::Borrowed(None) => return true,
                Binding::Borrowed(Some(source)) => v = source,
            }
        }
    }

    fn read(&mut self, b: BlockId, v: VarId, counts: &Counts, how: &str) {
        self.object(b, v);
        if !self.readable(v, counts) {
            self.error(b, format!("{v:?} is {how} after its last reference is gone"));
        }
    }

    /// A borrowing use of atom `a`.
    fn read_atom(&mut self, b: BlockId, a: Atom, counts: &Counts) {
        if let Atom::Var(v) = a {
            self.read(b, v, counts, "read");
        }
    }

    /// Gives up one of `v`'s references.
    fn consume(&mut self, b: BlockId, v: VarId, counts: &mut Counts, how: &str) {
        match counts.get_mut(&v) {
            Some(1) => {
                counts.remove(&v);
            }
            Some(n) => *n -= 1,
            None => self.error(b, format!("{v:?} is {how} without a reference of its own")),
        }
    }

    /// Passes `args` to `callee`: consumes those it owns, and returns those it borrows.
    fn pass(&mut self, b: BlockId, callee: &Func, args: Range<Atom>, counts: &mut Counts) -> Vec<Atom> {
        let (args, tokens) = {
            let all = self.f.atoms(args);
            all.split_at(all.len().saturating_sub(callee.tokens as usize))
        };
        for &t in tokens {
            if let Atom::Var(v) = t {
                self.token(b, v, counts, "given");
            }
        }
        let args = args.iter().enumerate();
        let (borrowed, owned): (Vec<_>, Vec<_>) = args.partition(|&(i, _)| callee.borrows(i));
        let atoms = |these: Vec<(usize, &Atom)>| these.into_iter().map(|(_, &a)| a).collect();
        let owned: Vec<Atom> = atoms(owned);
        self.consume_atoms(b, &owned, counts);
        atoms(borrowed)
    }

    /// Checks that `v`, counted or read, is no token.
    fn object(&mut self, b: BlockId, v: VarId) {
        if self.tokens[v.index()] {
            self.error(b, format!("{v:?}, a token, is used as an object"));
        }
    }

    /// A use of token `v`, which consumes it.
    fn token(&mut self, b: BlockId, v: VarId, counts: &mut Counts, how: &str) {
        if !self.tokens[v.index()] {
            self.error(b, format!("{v:?}, no token, is {how}"));
        }
        self.consume(b, v, counts, how);
    }

    /// Consuming uses of `atoms`: their pointer-like variables give up a reference each.
    fn consume_atoms(&mut self, b: BlockId, atoms: &[Atom], counts: &mut Counts) {
        for &a in atoms {
            if let Atom::Var(v) = a
                && self.counted(v)
            {
                self.object(b, v);
                self.consume(b, v, counts, "consumed");
            }
        }
    }

    /// A path ends at the end of `b`: nothing may own a reference.
    fn end_path(&mut self, b: BlockId, counts: Counts) {
        let mut kept: Vec<VarId> = counts.into_keys().collect();
        kept.sort_unstable();
        for v in kept {
            self.error(b, format!("{v:?} still owns a reference at the end of a path"));
        }
    }

    /// `b` goes to `to` holding `counts`: the first way into `to` fixes its counts, and every
    /// other must hold the same.
    fn arrive(&mut self, b: BlockId, to: BlockId, counts: Counts, into: &mut [Option<Counts>]) {
        match &into[to.index()] {
            None => into[to.index()] = Some(counts),
            Some(first) if *first == counts => {}
            Some(_) => self.error(b, format!("ways into {to:?} own different references")),
        }
    }
}

#[cfg(test)]
mod tests {
    use nuni_core::StrId;

    use super::*;
    use crate::check::tests::{Build, list_program, place};
    use crate::ir::Top;

    /// `f s x`: `c = Con [s, x]` (consuming `s`), `t = Tag c`, `h = Field c 0` duplicated, `c`
    /// dropped, then a switch on `t`: one arm jumps to `k h`, the other drops `h` and jumps to
    /// `k "s"`; `k r` returns `r`. `edit` changes the entry's statements and the second arm's
    /// first.
    fn program(edit: impl FnOnce(&mut Vec<Stmt>, &mut Vec<Stmt>, [VarId; 5])) -> Low {
        use Layout::{Int, Ptr};
        let mut low = Low::default();
        let mut b = Build::new(0, Ptr, &mut low);
        let (s, x) = (b.var(Ptr, &mut low), b.var(Int, &mut low));
        let (c, t, h, r) = (
            b.var(Ptr, &mut low),
            b.var(Int, &mut low),
            b.var(Ptr, &mut low),
            b.var(Ptr, &mut low),
        );
        let fields = b.atoms(&[Atom::Var(s), Atom::Var(x)]);
        let mut stmts = vec![
            Stmt::Let { var: c, op: Op::Con(1, fields) },
            Stmt::Let { var: t, op: Op::Tag(Atom::Var(c), None) },
            Stmt::Let { var: h, op: Op::Field(Atom::Var(c), place(0)) },
            Stmt::Dup(h),
            Stmt::Drop(c),
        ];
        let mut arm = vec![Stmt::Drop(h)];
        edit(&mut stmts, &mut arm, [s, x, c, h, r]);
        let n = stmts.len() as u32;
        b.f.arms = vec![(0, BlockId(2))];
        let switch =
            End::Switch { on: Atom::Var(t), arms: Range::new(0, 1), default: Some(BlockId(3)) };
        b.block_of(&[s, x], None, &stmts, switch);
        let k = {
            let r_atoms = b.atoms(&[Atom::Var(r)]);
            b.block_of(&[r], Some((BlockId::ENTRY, 0)), &[], End::Return(r_atoms))
        };
        let with_h = b.atoms(&[Atom::Var(h)]);
        b.block_of(&[], Some((BlockId::ENTRY, n)), &[], End::Jump(k, with_h));
        let with_s = b.atoms(&[Atom::Str(StrId(0))]);
        b.block_of(&[], Some((BlockId::ENTRY, n)), &arm, End::Jump(k, with_s));
        low.funcs.push(b.f);
        low.roots = vec![Top::Func(FuncId(0))];
        low
    }

    #[test]
    fn passing_a_block_gives_the_item_and_next_block_their_own_references() {
        assert_eq!(check_ownership(&list_program(|_, _| {})), Ok(()));
    }

    #[test]
    fn pass_must_keep_the_item_and_next_in_their_own_slots() {
        let low = list_program(|b, s| {
            let Stmt::Pass { kept, .. } = &mut s[6] else { unreachable!() };
            // Both borrow from the same block. The final word must be Next.
            *kept = b.atoms(&[Atom::Var(VarId(7)), Atom::Var(VarId(5))]);
        });
        check_ownership(&low).expect_err("Next in the item slot, Item in the continuation slot");
    }

    #[test]
    fn list_operations_obey_ownership() {
        let rejects = |low: Low, rule: &str| {
            check(&low).expect("layouts and scope are sound");
            let errors = check_ownership(&low).expect_err(rule);
            assert!(errors.iter().any(|e| e.message.contains(rule)), "{rule}: {errors:?}");
        };
        // Item, Next and After independently require a readable block.
        for index in [2, 4, 5] {
            let low = list_program(|_, s| {
                // Drop the owner just before this read, and duplicate it just
                // afterwards. Only this read can report a read after release.
                s.insert(index, Stmt::Drop(VarId(3)));
                s.insert(index + 2, Stmt::Dup(VarId(3)));
            });
            rejects(low, "VarId(3) is read after its last reference");
        }
        // Neither the borrowed item nor Next may be consumed before Pass.
        for v in [5, 7] {
            rejects(
                list_program(|_, s| s.insert(6, Stmt::Drop(VarId(v)))),
                &format!("VarId({v}) is dropped without a reference"),
            );
        }
        // Cons consumes the head and tail. Pass consumes the block. Add and Built
        // consume the kept item, the builder, and the continuation.
        for (index, v) in [(0, 0), (0, 1), (6, 3), (7, 12), (7, 5), (8, 9), (8, 7)] {
            rejects(
                list_program(|_, s| s.insert(index, Stmt::Drop(VarId(v)))),
                &format!("VarId({v}) is consumed without a reference"),
            );
        }
        rejects(
            list_program(|b, s| {
                let Stmt::Pass { kept, .. } = &mut s[6] else { unreachable!() };
                *kept = b.atoms(&[Atom::Var(VarId(0)), Atom::Var(VarId(7))]);
            }),
            "is taken from VarId(3), not its field",
        );
        rejects(
            list_program(|b, s| {
                let Stmt::Pass { kept, .. } = &mut s[6] else { unreachable!() };
                *kept = b.atoms(&[Atom::Hole, Atom::Var(VarId(7))]);
            }),
            "VarId(5) is consumed without a reference",
        );
    }

    #[test]
    fn a_counted_program_checks() {
        assert_eq!(check_ownership(&program(|_, _, _| {})), Ok(()));
    }

    /// A borrowed parameter is never given up, and what is read of it stays readable.
    #[test]
    fn a_borrowed_parameter_is_its_callers() {
        let mut low = program(|_, _, _| {});
        low.funcs[FuncId(0)].borrowed = vec![true];
        let errors = check_ownership(&low).expect_err("it is put in an object");
        assert!(errors[0].message.contains("VarId(0) is consumed without a reference"));
        let mut low = program(|s, _, [x, ..]| s.insert(0, Stmt::Dup(x)));
        low.funcs[FuncId(0)].borrowed = vec![true];
        assert_eq!(check_ownership(&low), Ok(()));
    }

    #[test]
    fn each_broken_rule_is_reported() {
        let broken: Vec<(&str, Low)> = vec![
            (
                "VarId(2) still owns a reference at the end of a path",
                program(|s, _, _| {
                    s.pop();
                }),
            ),
            (
                "VarId(2) is dropped without a reference",
                program(|s, _, [_, _, c, ..]| {
                    s.push(Stmt::Drop(c));
                }),
            ),
            (
                "VarId(4) is consumed without a reference",
                program(|s, _, _| {
                    s.remove(3);
                }),
            ),
            (
                "VarId(2) is read after its last reference is gone",
                program(|s, _, _| {
                    let drop = s.pop().expect("the drop");
                    s.insert(2, drop);
                }),
            ),
            (
                "VarId(0) is consumed without a reference",
                program(|s, _, [x, ..]| {
                    s.insert(0, Stmt::Drop(x));
                }),
            ),
            (
                "ways into BlockId(1) own different references",
                program(|_, arm, _| {
                    arm.clear();
                }),
            ),
            (
                "a count of VarId(1), a scalar",
                program(|s, _, [_, x, ..]| {
                    s.push(Stmt::Dup(x));
                }),
            ),
        ];
        for (rule, low) in broken {
            let errors = check_ownership(&low).expect_err(rule);
            assert!(
                errors.iter().any(|e| e.message.contains(rule)),
                "{rule}: {:?}",
                errors.iter().map(|e| &e.message).collect::<Vec<_>>()
            );
        }
    }
}
