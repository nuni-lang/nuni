//! Precise reference counting (`language.md`, *Low IR and Perceus*; Reinking, Xie, de Moura
//! and Leijen, "Perceus: Garbage Free Reference Counting with Reuse", PLDI 2021), with borrowed
//! parameters (Ullrich and de Moura, "Counting Immutable Beans", IFL 2019).
//!
//! A pointer-like variable owns a reference or borrows. A parameter and the value of an
//! operation that makes one own theirs. A consuming use (an operand of an application or an
//! object made, a value stored, a return, a jump's argument, an owned parameter's argument)
//! takes the reference over at the variable's last use, and is preceded by a `dup` at every
//! earlier one. A variable whose last use borrows (a borrowing primitive's or parameter's operand,
//! the object of a `Field` or a `Tag`) is dropped right after it; one never used is dropped where
//! it is bound. A block's dead parameters are dropped as it starts, and a switch's arm drops, as
//! it starts, what its switch kept for other arms. A jump keeps alive what its target uses of the
//! variables in scope there, so that block's free variables stay owned across the jump. Only
//! pointer-like variables are counted; literals, constants and holes are not.
//!
//! The value of a `Field` borrows from its object, which its uses keep alive. If something
//! consumes it, or its memory or that of what is under it could be reused, and the object is
//! owned, it is given a reference by a `dup` right after it is read instead: with the object's
//! drop the two cancel out where no one else holds the object ([`crate::reuse()`]). So is one
//! looked at once a call has consumed another field of the object, which would otherwise be held
//! twice during the call. The value of a top-level value borrows for good.
//!
//! What [`Op::Item`] and [`Op::Next`] read of a list's block is a field of it here. A block frees
//! its elements at once, so a list is owned, to be taken apart on the way, only for what a pointer
//! in its elements is worth.
//!
//! A parameter is borrowed ([`Func::borrowed`]) if the function only looks at it and what is
//! under it: a fold or a lookup then counts nothing on its way. It is owned if it is consumed,
//! or if an object under it is followed by one made of its size, which could take its place, or if
//! a list or a string under it is changed, which can be done in place only if no one else holds it. A
//! function closures are made of owns all, as an unknown caller gives all. A loop stays one: a
//! self tail call can drop nothing after it, so a parameter it passes something of its own to is
//! owned, and so for a tail call within a group of functions calling each other.
//!
//! Liveness is computed backwards over each function's blocks in reverse [`Func::forward`]
//! order, every successor before the block going to it, as one pass: a block's live set is a
//! list of the variables it holds, so the work is the size of the sets, never blocks times
//! variables, and no walk recurses.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Idx, IndexVec, Range};
use nuni_core::{Layout, LayoutId};
use nuni_low::{Atom, Block, BlockId, Cell, End, Func, FuncId, Low, Op, Shape, Stmt, Var, VarId};

/// Counts `low`'s references: `dup` and `drop` wherever they belong. Debug builds check the
/// result (B-I3, B-I6).
pub fn perceus(low: &mut Low) {
    let (copies, owned) = consuming(low);
    let borrowed = borrowed(low, &owned);
    for (g, b) in borrowed.iter_enumerated() {
        low.funcs[g].borrowed = b.clone();
    }
    let none = Copies::default();
    for g in 0..low.funcs.len() {
        let g = FuncId::from_usize(g);
        // The function that chooses calls the one it is chosen over.
        let copies = if copies.values().any(|&(either, _)| either == g) { &none } else { &copies };
        let owners = Uses::new(&low.funcs[g], &borrowed).owners(low, &low.funcs[g]);
        Counter::new(&low.funcs[g], owners, &borrowed, copies).count(&mut low.funcs[g]);
    }
    #[cfg(debug_assertions)]
    if let Err(e) = nuni_low::check_ownership(low) {
        panic!("Perceus broke B-I3 or B-I6: {:?}", &e[..e.len().min(3)]);
    }
}

/// Which parameters each function borrows, by position.
type Borrowed = IndexVec<FuncId, Vec<bool>>;

/// What callers with no more use for the parameter given call in place of each function that has
/// a copy which owns it.
type Copies = HashMap<FuncId, (FuncId, usize)>;

/// Copies each function that walks down what it borrows, as a fold does: the copy owns that and
/// frees it on its way, for callers with no more use for it. Freed by a `drop` after the walk,
/// each object would be brought into the cache twice. What others hold too is walked as before,
/// as the copy would count each object of it: a third function decides. Also gives the parameters
/// the copies own.
fn consuming(low: &mut Low) -> (Copies, Vec<(FuncId, usize)>) {
    let int = low.layouts.intern(Layout::Int);
    let mut owned = Vec::new();
    let borrowed = borrowed(low, &[]);
    let mut copies = Copies::default();
    for g in 0..low.funcs.len() {
        let g = FuncId::from_usize(g);
        let f = &low.funcs[g];
        let uses = Uses::new(f, &borrowed);
        let params = f.params(BlockId::ENTRY);
        let calls = f.stmts.iter().filter_map(|s| match *s {
            Stmt::Let { op: Op::Call(h, args), .. } if h == g => Some(args),
            _ => None,
        });
        let jumps = f.blocks.iter().filter_map(|b| match b.end {
            End::Jump(BlockId::ENTRY, args) => Some(args),
            _ => None,
        });
        let turns: Vec<_> = calls.chain(jumps).collect();
        let walked = (0..params.len()).find(|&i| {
            borrows(&borrowed, g, i)
                && (!uses.bare[params[i].index()] || uses.refilled[params[i].index()])
                && turns.iter().any(|&args| match f.atoms(args)[i] {
                    Atom::Var(v) => v != params[i] && uses.root(v) == params[i],
                    _ => false,
                })
        });
        let Some(i) = walked else { continue };
        let mut copy = f.clone();
        let h = FuncId::from_usize(low.funcs.len());
        for s in &mut copy.stmts {
            if let Stmt::Let { op: Op::Call(to, _), .. } = s
                && *to == g
            {
                *to = h;
            }
        }
        low.funcs.push(copy);
        owned.push((h, i));
        let either = low.funcs.push(either(&low.funcs[g], g, h, i, int));
        owned.push((either, i));
        copies.insert(g, (either, i));
    }
    (copies, owned)
}

/// The function that calls `h`, a copy of `f` which owns parameter `i`, if its argument is an
/// object no one else holds, and otherwise `f`, which is `g`.
fn either(f: &Func, g: FuncId, h: FuncId, i: usize, int: LayoutId) -> Func {
    let params = f.params(BlockId::ENTRY);
    let vars: IndexVec<VarId, Var> = params.iter().map(|&p| f.vars[p]).collect();
    let params: Vec<VarId> = vars.iter_enumerated().map(|(v, _)| v).collect();
    let mut e = Func {
        site: f.site,
        captured: f.captured,
        borrowed: Vec::new(),
        tokens: 0,
        ret: f.ret.clone(),
        blocks: IndexVec::new(),
        stmts: Vec::new(),
        atoms: params.iter().map(|&p| Atom::Var(p)).collect(),
        arms: vec![(1, BlockId::from_usize(1)), (0, BlockId::from_usize(2))],
        vars,
        params,
    };
    let args = Range::since(0, &e.atoms);
    let on = e.bind(Op::Sole(Atom::Var(e.params[i])), int);
    e.blocks.push(Block {
        params: Range::since(0, &e.params),
        stmts: Range::since(0, &e.stmts),
        end: End::Switch { on, arms: Range::since(0, &e.arms), default: None },
        scope: None,
    });
    for to in [h, g] {
        let start = e.stmts.len();
        let first = VarId::from_usize(e.vars.len());
        let mut results = vec![e.bind(Op::Call(to, args), f.ret[0])];
        results.extend((1..).zip(&f.ret[1..]).map(|(k, &l)| e.bind(Op::Result(first, k), l)));
        let end = End::Return(Range::push(&mut e.atoms, results));
        let stmts = Range::since(start, &e.stmts);
        e.blocks.push(Block { params: Range::default(), stmts, end, scope: Some((BlockId::ENTRY, 1)) });
    }
    e
}

/// Whether `borrowed` says function `g` borrows its parameter `i`.
fn borrows(borrowed: &Borrowed, g: FuncId, i: usize) -> bool {
    borrowed[g].get(i).is_some_and(|&b| b)
}

/// The parameters each function of `low` can borrow, those of `kept` aside: all of them at first,
/// then fewer until each function agrees with what those it calls do.
fn borrowed(low: &Low, kept: &[(FuncId, usize)]) -> Borrowed {
    let mut borrowed: Borrowed = (low.funcs.iter())
        .map(|f| {
            let params = f.params(BlockId::ENTRY).iter();
            params.map(|&p| low.layouts[f.vars[p].layout] == Layout::Ptr).collect()
        })
        .collect();
    for &(g, i) in kept {
        borrowed[g][i] = false;
    }
    let mut callers: IndexVec<FuncId, Vec<FuncId>> = low.funcs.iter().map(|_| Vec::new()).collect();
    for (id, f) in low.funcs.iter_enumerated() {
        for &s in &f.stmts {
            match s {
                Stmt::Let { op: Op::Closure(g, _), .. } => borrowed[g].fill(false),
                Stmt::Let { op: Op::Call(g, _), .. } => callers[g].push(id),
                _ => {}
            }
        }
    }
    let groups = groups(low);
    let mut queue: Vec<FuncId> = (0..low.funcs.len()).map(FuncId::from_usize).collect();
    let mut queued: IndexVec<FuncId, bool> = queue.iter().map(|_| true).collect();
    while let Some(id) = queue.pop() {
        queued[id] = false;
        let f = &low.funcs[id];
        let uses = Uses::new(f, &borrowed);
        let mut owned: Vec<(FuncId, usize)> = Vec::new();
        for (i, &p) in f.params(BlockId::ENTRY).iter().enumerate() {
            if uses.consumed[p.index()] || uses.reused[p.index()] {
                owned.push((id, i));
            }
        }
        // What a loop's next turn borrows must be borrowed from outside the loop.
        let lent = |a: Atom| match a {
            Atom::Var(v) => {
                let root = uses.root(v);
                match f.params(BlockId::ENTRY).iter().position(|&p| p == root) {
                    Some(i) => borrows(&borrowed, id, i) && !owned.contains(&(id, i)),
                    None => uses.global[root.index()],
                }
            }
            _ => true,
        };
        let mut looped = Vec::new();
        for (b, block) in f.blocks.iter_enumerated() {
            let call = |(i, s): (usize, &Stmt)| match *s {
                Stmt::Let { op: Op::Call(g, args), .. }
                    if groups[g] == groups[id] && f.tail_call(b, i) =>
                {
                    Some((g, args))
                }
                _ => None,
            };
            let (g, args) = match block.end {
                End::Jump(BlockId::ENTRY, args) => (id, args),
                _ => match f.stmts(b).iter().enumerate().find_map(call) {
                    Some(call) => call,
                    None => continue,
                },
            };
            let atoms = f.atoms(args).iter().enumerate();
            looped.extend(atoms.filter(|&(_, &a)| !lent(a)).map(|(i, _)| (g, i)));
        }
        for (g, i) in owned.into_iter().chain(looped) {
            if !borrows(&borrowed, g, i) {
                continue;
            }
            borrowed[g][i] = false;
            for &h in callers[g].iter().chain([&g]) {
                if !std::mem::replace(&mut queued[h], true) {
                    queue.push(h);
                }
            }
        }
    }
    borrowed
}

/// A number for each function, the same for two that call each other, however far around
/// (strongly connected components; Kosaraju's algorithm, on stacks of its own).
fn groups(low: &Low) -> IndexVec<FuncId, usize> {
    let n = low.funcs.len();
    let mut calls: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut callers: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (id, f) in low.funcs.iter_enumerated() {
        for &s in &f.stmts {
            if let Stmt::Let { op: Op::Call(g, _), .. } = s {
                calls[id.index()].push(g.index());
                callers[g.index()].push(id.index());
            }
        }
    }
    let mut finished = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    for start in 0..n {
        let mut stack = vec![(start, 0)];
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        while let Some((at, next)) = stack.last_mut() {
            match calls[*at].get(*next) {
                Some(&g) => {
                    *next += 1;
                    if !std::mem::replace(&mut seen[g], true) {
                        stack.push((g, 0));
                    }
                }
                None => {
                    finished.push(*at);
                    stack.pop();
                }
            }
        }
    }
    let mut group = vec![usize::MAX; n];
    for &start in finished.iter().rev() {
        let mut stack = vec![start];
        while let Some(f) = stack.pop() {
            if group[f] == usize::MAX {
                group[f] = start;
                stack.extend(&callers[f]);
            }
        }
    }
    group.into_iter().collect()
}

/// What stands among the sizes of objects made for an element like `cell` added to a list being
/// built: more than any object's size.
fn added(cell: Cell) -> u32 {
    1 << 31 | cell.width << 8 | cell.pointers
}

/// How a function uses its variables.
struct Uses {
    /// The object each variable is a field of, if it is one.
    from: Vec<Option<VarId>>,
    /// Whether something consumes each variable.
    consumed: Vec<bool>,
    /// Whether an object is made after a field of the variable is read, as large as it is, or
    /// one of its fields is a list or a string changed in place: if someone else held the object,
    /// they would hold the field too, and it would be copied. Holds too of what such a variable is
    /// under.
    reused: Vec<bool>,
    /// Whether each variable is a top-level value.
    global: Vec<bool>,
    /// Whether each variable is a block whose elements hold no pointer.
    bare: Vec<bool>,
    /// Whether an element like its own is added to a list being built after an element of each
    /// variable, a block, is read: it could take that one's place ([`crate::refill()`]).
    refilled: Vec<bool>,
    /// Whether each variable is a block an element was found in by its index: the list is not gone
    /// through from its front, so nothing is moved out of it.
    sought: Vec<bool>,
}

impl Uses {
    fn new(f: &Func, borrowed: &Borrowed) -> Uses {
        let n = f.vars.len();
        let mut uses = Uses {
            from: vec![None; n],
            consumed: vec![false; n],
            reused: vec![false; n],
            global: vec![false; n],
            bare: vec![false; n],
            refilled: vec![false; n],
            sought: vec![false; n],
        };
        for s in &f.stmts {
            if let Stmt::Let { var, op: Op::Seek(..) } = *s {
                uses.sought[var.index()] = true;
            }
        }
        // The sizes of the objects each block makes, and those the arms after it do.
        let mut made: Vec<Vec<u32>> = vec![Vec::new(); f.blocks.len()];
        // What is changed in place if no one else holds it.
        let mut changed: Vec<Atom> = Vec::new();
        let order = f.forward().expect("B-I3: control loops only through the entry");
        for &b in order.iter().rev() {
            let mut sizes = match f.blocks[b].end {
                End::Switch { .. } => {
                    f.successors(b).flat_map(|arm| made[arm.index()].iter().copied()).collect()
                }
                _ => Vec::new(),
            };
            uses.end(f, b);
            for &s in f.stmts(b).iter().rev() {
                match s {
                    Stmt::Store { value, .. } => uses.consume(value),
                    Stmt::Let { var, op } => match op {
                        Op::Field(Atom::Var(of), place) => {
                            uses.from[var.index()] = Some(of);
                            let Shape { fields, .. } = place.shape;
                            uses.reused[of.index()] |= sizes.contains(&fields);
                        }
                        // An element's pointer kept is moved out of a block no one else holds.
                        Op::Item { block: Atom::Var(of), .. } => {
                            uses.from[var.index()] = Some(of);
                            uses.reused[of.index()] |=
                                uses.consumed[var.index()] && !uses.sought[of.index()];
                        }
                        Op::Next(cell, Atom::Var(of), _) => {
                            uses.from[var.index()] = Some(of);
                            uses.bare[of.index()] = cell.pointers == 0;
                            uses.refilled[of.index()] |= sizes.contains(&added(cell));
                        }
                        Op::Seek(Atom::Var(of), ..) => uses.from[var.index()] = Some(of),
                        Op::Global(_) => uses.global[var.index()] = true,
                        Op::Con(_, args) => {
                            if !sizes.contains(&args.len) {
                                sizes.push(args.len);
                            }
                            f.atoms(args).iter().for_each(|&a| uses.consume(a));
                        }
                        Op::Add(cell, args) => {
                            sizes.push(added(cell));
                            f.atoms(args).iter().for_each(|&a| uses.consume(a));
                        }
                        Op::Closure(_, args) | Op::Cons(_, args) | Op::Built(args) => {
                            f.atoms(args).iter().for_each(|&a| uses.consume(a))
                        }
                        Op::Set(_, args) | Op::Push(_, args) | Op::Append(_, args) => {
                            f.atoms(args).iter().for_each(|&a| uses.consume(a));
                            changed.extend(f.atoms(args));
                        }
                        Op::Prim(p, args) if p.consumes() => {
                            f.atoms(args).iter().for_each(|&a| uses.consume(a));
                            changed.extend(f.atoms(args));
                        }
                        Op::Apply(func, args) => {
                            uses.consume(func);
                            f.atoms(args).iter().for_each(|&a| uses.consume(a));
                        }
                        Op::Call(g, args) => {
                            for (i, &a) in f.atoms(args).iter().enumerate() {
                                if !borrows(borrowed, g, i) {
                                    uses.consume(a);
                                }
                            }
                        }
                        _ => {}
                    },
                    Stmt::Dup(_) | Stmt::Drop(_) | Stmt::Free(_) | Stmt::Pass { .. } => {
                        unreachable!("Low counted twice")
                    }
                }
            }
            made[b.index()] = sizes;
        }
        for a in changed {
            if let Atom::Var(v) = a
                && let Some(of) = uses.from[v.index()]
            {
                uses.reused[of.index()] = true;
            }
        }
        for v in 0..n {
            if uses.reused[v] {
                let mut at = uses.from[v];
                while let Some(of) = at
                    && !std::mem::replace(&mut uses.reused[of.index()], true)
                {
                    at = uses.from[of.index()];
                }
            }
        }
        uses
    }

    fn end(&mut self, f: &Func, b: BlockId) {
        match f.blocks[b].end {
            End::Return(args) => f.atoms(args).iter().for_each(|&a| self.consume(a)),
            // Whether the entry's parameters own what the next turn gives is for `lent`.
            End::Jump(BlockId::ENTRY, _) | End::Switch { .. } => {}
            End::Jump(_, args) => f.atoms(args).iter().for_each(|&a| self.consume(a)),
        }
    }

    fn consume(&mut self, a: Atom) {
        if let Atom::Var(v) = a {
            self.consumed[v.index()] = true;
        }
    }

    /// The variable, no field, that `v` is under.
    fn root(&self, mut v: VarId) -> VarId {
        while let Some(of) = self.from[v.index()] {
            v = of;
        }
        v
    }

    /// Whether each variable is a field looked at while or after a call consumes another field
    /// of the same object. Were it to borrow, the object would be kept for it, and with that a
    /// second reference to what the call was given, which it could not change in place: in
    /// `Done a state -> next a state`, a `next` that only looks at `a` would copy each list of
    /// `state` it changes.
    fn outlives(&self, low: &Low, f: &Func) -> Vec<bool> {
        let mut outlives = vec![false; f.vars.len()];
        // The variables a call consumed a field of so far; blocks in an order that has each after
        // those before it, so a block of another arm may count too, which costs little.
        let mut given = vec![false; f.vars.len()];
        let field = |a: Atom| match a {
            Atom::Var(v) if self.from[v.index()].is_some() => Some((v, self.root(v))),
            _ => None,
        };
        for b in f.forward().expect("B-I3: control loops only through the entry") {
            for s in f.stmts(b) {
                let Stmt::Let { op, .. } = *s else { continue };
                let (looked, args) = match op {
                    Op::Call(_, args) | Op::Apply(_, args) => {
                        let borrows = |i| matches!(op, Op::Call(g, _) if low.funcs[g].borrows(i));
                        for (i, &a) in f.atoms(args).iter().enumerate() {
                            if !borrows(i)
                                && let Some((v, root)) = field(a)
                                && low.layouts[f.vars[v].layout] == Layout::Ptr
                            {
                                given[root.index()] = true;
                            }
                        }
                        (None, args)
                    }
                    Op::Prim(_, args) => (None, args),
                    Op::Tag(a, _) => (Some(a), Range::default()),
                    _ => continue,
                };
                for (v, root) in f.atoms(args).iter().copied().chain(looked).filter_map(field) {
                    outlives[v.index()] |= given[root.index()];
                }
            }
        }
        outlives
    }

    /// Who owns each variable of `f`, whose borrowed parameters are known.
    fn owners(mut self, low: &Low, f: &Func) -> Vec<Owner> {
        for block in f.blocks.iter() {
            if let End::Jump(BlockId::ENTRY, args) = block.end {
                for (i, &a) in f.atoms(args).iter().enumerate() {
                    if !f.borrows(i) {
                        self.consume(a);
                    }
                }
            }
        }
        // A field consumed, or under which one is, is worth a reference of its own.
        let outlives = self.outlives(low, f);
        let mut wanted: Vec<bool> = (f.vars.iter().enumerate())
            .map(|(v, var)| {
                low.layouts[var.layout] == Layout::Ptr
                    && (self.consumed[v] || self.reused[v] || outlives[v])
            })
            .collect();
        for v in 0..f.vars.len() {
            if wanted[v] {
                let mut at = self.from[v];
                while let Some(of) = at
                    && self.from[of.index()].is_some()
                    && !std::mem::replace(&mut wanted[of.index()], true)
                {
                    at = self.from[of.index()];
                }
            }
        }
        let params = f.params(BlockId::ENTRY);
        let mut owners: Vec<Owner> = (f.vars.iter().enumerate())
            .map(|(v, var)| match low.layouts[var.layout] {
                Layout::Ptr if self.global[v] => Owner::Lent,
                Layout::Ptr => Owner::Itself,
                _ => Owner::Scalar,
            })
            .collect();
        for (i, &p) in params.iter().enumerate() {
            if f.borrows(i) {
                owners[p.index()] = Owner::Lent;
            }
        }
        // An object is bound before its fields are read, so before the block that reads them,
        // but not numbered before: each field's owner is found from its object's.
        let mut known: Vec<bool> = self.from.iter().map(Option::is_none).collect();
        for v in 0..f.vars.len() {
            let mut path = Vec::new();
            let mut at = v;
            while !known[at] {
                path.push(at);
                at = self.from[at].expect("a field").index();
            }
            for v in path.into_iter().rev() {
                let of = self.from[v].expect("a field");
                known[v] = true;
                if owners[v] != Owner::Scalar {
                    owners[v] = match owners[of.index()] {
                        Owner::Lent => Owner::Lent,
                        _ if wanted[v] => Owner::Itself,
                        Owner::Itself => Owner::Of(of),
                        Owner::Of(root) => Owner::Of(root),
                        Owner::Scalar => unreachable!("a scalar's field"),
                    };
                }
            }
        }
        owners
    }
}

/// Who owns the reference a variable is read through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Owner {
    /// No one: it is not pointer-like.
    Scalar,
    /// The variable.
    Itself,
    /// Another, of whose object it is a part.
    Of(VarId),
    /// The function's caller, or the program.
    Lent,
}

/// A block, counted.
#[derive(Default)]
struct Counted {
    /// The variables live as it starts, its parameters aside.
    live: Vec<VarId>,
    /// The variables it drops as it starts.
    drops: Vec<VarId>,
    /// Its statements, counts included.
    stmts: Vec<Stmt>,
    /// Where each of its statements, and its end, now starts in `stmts`.
    at: Vec<u32>,
}

/// One function's liveness and counts.
struct Counter<'b> {
    borrowed: &'b Borrowed,
    copies: &'b Copies,
    owners: Vec<Owner>,
    /// Whether each variable that owns its reference is live at the point the walk is at, and
    /// the variables marked.
    live: Vec<bool>,
    marked: Vec<VarId>,
    blocks: Vec<Counted>,
}

impl<'b> Counter<'b> {
    fn new(f: &Func, owners: Vec<Owner>, borrowed: &'b Borrowed, copies: &'b Copies) -> Self {
        let blocks = f.blocks.iter().map(|_| Counted::default()).collect();
        Counter { borrowed, copies, live: vec![false; f.vars.len()], owners, marked: Vec::new(), blocks }
    }

    /// Counts `f`'s blocks, successors first, then rebuilds its statements from them.
    fn count(mut self, f: &mut Func) {
        let order = f.forward().expect("B-I3: control loops only through the entry");
        for &b in order.iter().rev() {
            self.block(f, b);
        }
        self.rebuild(f);
    }

    /// Marks `v` live; whether it already was.
    fn mark(&mut self, v: VarId) -> bool {
        let was = std::mem::replace(&mut self.live[v.index()], true);
        if !was {
            self.marked.push(v);
        }
        was
    }

    /// A consuming use of `a`, walking backwards into `rev`: the last use of a variable that
    /// owns its reference takes it over, any other is given its own.
    fn consume(&mut self, a: Atom, rev: &mut Vec<Stmt>) {
        let Atom::Var(v) = a else { return };
        match self.owners[v.index()] {
            Owner::Scalar => {}
            Owner::Itself => {
                if self.mark(v) {
                    rev.push(Stmt::Dup(v));
                }
            }
            Owner::Of(root) => {
                self.borrow(Atom::Var(root), rev);
                rev.push(Stmt::Dup(v));
            }
            Owner::Lent => rev.push(Stmt::Dup(v)),
        }
    }

    /// A borrowing use of `a`, walking backwards into `rev`: the last use drops what owns it
    /// after.
    fn borrow(&mut self, a: Atom, rev: &mut Vec<Stmt>) {
        let Atom::Var(v) = a else { return };
        let owner = match self.owners[v.index()] {
            Owner::Itself => v,
            Owner::Of(root) => root,
            Owner::Scalar | Owner::Lent => return,
        };
        if !self.mark(owner) {
            rev.push(Stmt::Drop(owner));
        }
    }

    /// What a call of `g` on `args` calls, when what follows it is counted: the copy of `g` that
    /// frees what it walks down, if nothing else has a use for that.
    fn callee(&self, f: &Func, g: FuncId, args: Range<Atom>) -> FuncId {
        let Some(&(copy, i)) = self.copies.get(&g) else { return g };
        let args = f.atoms(args);
        let Atom::Var(v) = args[i] else { return g };
        let holds = |a: &Atom| match a {
            Atom::Var(w) => *w == v || self.owners[w.index()] == Owner::Of(v),
            _ => false,
        };
        let last = self.owners[v.index()] == Owner::Itself && !self.live[v.index()];
        if last && args.iter().filter(|a| holds(a)).count() == 1 { copy } else { g }
    }

    /// Counts block `b`, whose successors are counted.
    fn block(&mut self, f: &Func, b: BlockId) {
        let end = f.blocks[b].end;
        // What is live after the end.
        match end {
            End::Return(_) | End::Jump(BlockId::ENTRY, _) => {}
            End::Jump(to, _) => {
                for i in 0..self.blocks[to.index()].live.len() {
                    self.mark(self.blocks[to.index()].live[i]);
                }
            }
            End::Switch { .. } => self.switch(f, b),
        }
        let mut rev = Vec::new();
        match end {
            End::Return(args) => {
                for &a in f.atoms(args).iter().rev() {
                    self.consume(a, &mut rev);
                }
            }
            End::Jump(to, args) => {
                for (i, &a) in f.atoms(args).iter().enumerate().rev() {
                    if !(to == BlockId::ENTRY && f.borrows(i)) {
                        self.consume(a, &mut rev);
                    }
                }
            }
            End::Switch { .. } => {}
        }
        let stmts = f.stmts(b);
        // How many statements of `rev` come after statement `i`'s place, for each `i`; a block
        // declared after the last statement comes after the end's counts too.
        let mut after = vec![0; stmts.len() + 1];
        for (i, &s) in stmts.iter().enumerate().rev() {
            let (var, op) = match s {
                Stmt::Let { var, op } => (var, op),
                Stmt::Store { value, .. } => {
                    rev.push(s);
                    self.consume(value, &mut rev);
                    after[i] = rev.len();
                    continue;
                }
                Stmt::Dup(_) | Stmt::Drop(_) | Stmt::Free(_) | Stmt::Pass { .. } => {
                    unreachable!("Low counted twice")
                }
            };
            let used = std::mem::replace(&mut self.live[var.index()], false);
            let (op, s) = match op {
                Op::Call(g, args) => {
                    let op = Op::Call(self.callee(f, g, args), args);
                    (op, Stmt::Let { var, op })
                }
                _ => (op, s),
            };
            // What the operation borrows is dropped after it, if this is its last use.
            match op {
                Op::Prim(p, args) if !p.consumes() => {
                    for &a in f.atoms(args) {
                        self.borrow(a, &mut rev);
                    }
                }
                Op::Call(g, args) => {
                    for (i, &a) in f.atoms(args).iter().enumerate() {
                        // One the call consumes too is given a reference for that.
                        if borrows(self.borrowed, g, i) {
                            self.borrow(a, &mut rev);
                        }
                    }
                }
                Op::Field(of, _) | Op::Tag(of, _) | Op::Sole(of) => self.borrow(of, &mut rev),
                Op::Item { block: of, .. }
                | Op::Next(_, of, _)
                | Op::After(of, _)
                | Op::Seek(of, ..) => {
                    self.borrow(of, &mut rev)
                }
                Op::Slot(of, _) => self.borrow(Atom::Var(of), &mut rev),
                _ => {}
            }
            let read = matches!(op, Op::Field(..) | Op::Item { .. } | Op::Next(..) | Op::Seek(..) | Op::Global(_));
            if self.owners[var.index()] == Owner::Itself && used == read {
                rev.push(if used { Stmt::Dup(var) } else { Stmt::Drop(var) });
            }
            rev.push(s);
            match op {
                Op::Call(g, args) => {
                    for (i, &a) in f.atoms(args).iter().enumerate().rev() {
                        if !borrows(self.borrowed, g, i) {
                            self.consume(a, &mut rev);
                        }
                    }
                }
                Op::Closure(_, args)
                | Op::Con(_, args)
                | Op::Cons(_, args)
                | Op::Add(_, args)
                | Op::Built(args)
                | Op::Set(_, args)
                | Op::Push(_, args)
                | Op::Append(_, args) => {
                    for &a in f.atoms(args).iter().rev() {
                        self.consume(a, &mut rev);
                    }
                }
                Op::Apply(func, args) => {
                    for &a in f.atoms(args).iter().rev() {
                        self.consume(a, &mut rev);
                    }
                    self.consume(func, &mut rev);
                }
                Op::Prim(p, args) if p.consumes() => {
                    for &a in f.atoms(args).iter().rev() {
                        self.consume(a, &mut rev);
                    }
                }
                Op::Prim(..) | Op::Field(..) | Op::Tag(..) | Op::Sole(_) | Op::Global(_) | Op::Fail => {}
                Op::Item { .. } | Op::Next(..) | Op::After(..) | Op::Seek(..) => {}
                Op::Result(..) | Op::Root | Op::Filled(_) | Op::Slot(..) => {}
                Op::Take(..) | Op::Reuse { .. } => unreachable!("Low counted twice"),
                Op::Lend(..) | Op::More(..) | Op::Out { .. } | Op::Put(..) | Op::Cut(_) => {
                    unreachable!("a list is written in place only once counted")
                }
            }
            after[i] = rev.len();
        }
        let counted = &mut self.blocks[b.index()];
        for &p in f.params(b) {
            if std::mem::replace(&mut self.live[p.index()], false) {
                continue;
            }
            if self.owners[p.index()] == Owner::Itself {
                counted.drops.push(p);
            }
        }
        counted.at = after.iter().map(|&n| (rev.len() - n) as u32).collect();
        rev.reverse();
        counted.stmts = rev;
        for v in self.marked.drain(..) {
            if std::mem::replace(&mut self.live[v.index()], false) {
                counted.live.push(v);
            }
        }
    }

    /// Marks what switch `b`'s arms use live, and has each arm drop, as it starts, what only
    /// others use.
    fn switch(&mut self, f: &Func, b: BlockId) {
        let arms: Vec<BlockId> = f.successors(b).collect();
        for &arm in &arms {
            for i in 0..self.blocks[arm.index()].live.len() {
                self.mark(self.blocks[arm.index()].live[i]);
            }
        }
        let mut kept = self.marked.clone();
        kept.sort_unstable();
        for &arm in &arms {
            let counted = &mut self.blocks[arm.index()];
            for &v in &counted.live {
                self.live[v.index()] = false;
            }
            counted.drops.extend(kept.iter().filter(|v| self.live[v.index()]));
            for &v in &counted.live {
                self.live[v.index()] = true;
            }
        }
    }

    /// Rebuilds `f`'s statements from the counted blocks: each block's drops, then its
    /// statements; a block declared in another keeps its place among the other's statements.
    fn rebuild(self, f: &mut Func) {
        let mut stmts = Vec::with_capacity(f.stmts.len());
        let mut starts = Vec::with_capacity(self.blocks.len());
        for (block, counted) in f.blocks.iter_mut().zip(&self.blocks) {
            starts.push(counted.drops.len() as u32);
            let start = stmts.len();
            stmts.extend(counted.drops.iter().map(|&v| Stmt::Drop(v)));
            stmts.extend_from_slice(&counted.stmts);
            block.stmts = Range::since(start, &stmts);
        }
        for block in f.blocks.iter_mut() {
            if let Some((p, k)) = &mut block.scope {
                *k = starts[p.index()] + self.blocks[p.index()].at[*k as usize];
            }
        }
        f.stmts = stmts;
    }
}
