//! Reads an object's fields before something that is given one of them and could change it in place.
//!
//! `case tree of Node l x r -> node (insert l) x r` reads `x` and `r` where they are used, after
//! the call. The object would be kept until then, and hold `l` along with the call: `insert`
//! would never find itself its one holder, and copy the whole path down a tree no one else has.
//! With every field read first, the object is taken apart before the call. The same for
//! `{ r | items = List.push x r.items }`, which copied the list for each element.
//!
//! In one block that is moving the reads up. If the reads after it are in other blocks, as in
//!
//! ```text
//! let items = if isGood then List.push x r.items else r.items in { r | items = items }
//! ```
//!
//! all of them move to the block both are in, before it parts, if the object is used for nothing
//! but its fields from there on.
//!
//! The same for an object given to a call as a whole when only fields of it are read afterwards, as
//! in `let after = rule { state | depth = 1 } in { after | depth = state.depth }`: the call is then
//! the object's last use, and can change it in place. The object made for `{ state | depth = 1 }`
//! counts as such a call: it then has the only reference to each field.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Idx, IndexVec, Range};
use nuni_core::{Layout, Layouts};
use nuni_low::{Atom, Block, BlockId, End, Func, FuncId, Low, Op, Stmt, VarId};

/// Moves the reads of `low`, not yet counted, up over such calls. Debug builds check the result
/// (B-I3).
pub fn early(low: &mut Low) {
    let looking = looking(low);
    for f in low.funcs.iter_mut() {
        across(f, &low.layouts);
        within(f, &looking, &low.layouts);
    }
    #[cfg(debug_assertions)]
    if let Err(e) = nuni_low::check(low) {
        panic!("reading fields early broke B-I3: {:?}", &e[..e.len().min(3)]);
    }
}

/// What `s` is given that it could change in place or take apart, if no one else holds it, or that a
/// new object holds from then on, for something else to change.
fn given(s: Stmt) -> Option<Range<Atom>> {
    let Stmt::Let { op, .. } = s else { return None };
    match op {
        Op::Call(_, args)
        | Op::Apply(_, args)
        | Op::Con(_, args)
        | Op::Cons(_, args)
        | Op::Set(_, args)
        | Op::Push(_, args)
        | Op::Append(_, args) => Some(args),
        Op::Prim(p, args) if p.consumes() => Some(args),
        _ => None,
    }
}

/// The object each variable that reads a field reads it of.
fn read_of(f: &Func) -> Vec<Option<VarId>> {
    let mut from = vec![None; f.vars.len()];
    for s in &f.stmts {
        if let Stmt::Let { var, op: Op::Field(Atom::Var(of), _) } = *s {
            from[var.index()] = Some(of);
        }
    }
    from
}

/// The functions of `low` that only look at what they are given: they give no object, keep none,
/// have no effect and end.
fn looking(low: &Low) -> IndexVec<FuncId, bool> {
    let is_ptr = |f: &Func, a: Atom| low.atom_layout(f, a) == Layout::Ptr;
    let mut looking: IndexVec<FuncId, bool> = low.funcs.iter().map(|_| false).collect();
    let looks = |f: &Func, looking: &IndexVec<FuncId, bool>| {
        let op = |s: &Stmt| match *s {
            Stmt::Let { op, .. } => match op {
                Op::Field(..) | Op::Tag(..) | Op::Item { .. } | Op::Next(..) | Op::After(..) | Op::Seek(..) | Op::Result(..) => true,
                Op::Prim(p, _) => p.info().pure && !p.consumes(),
                Op::Call(g, _) => looking[g],
                _ => false,
            },
            _ => false,
        };
        let end = |b: &Block| match b.end {
            End::Return(args) => f.atoms(args).iter().all(|&a| !is_ptr(f, a)),
            End::Jump(to, args) => to != BlockId::ENTRY && f.atoms(args).iter().all(|&a| !is_ptr(f, a)),
            End::Switch { .. } => true,
        };
        f.blocks.iter().all(end) && f.stmts.iter().all(op)
    };
    // One whose calls are known to look does too: none that calls itself, however far around.
    loop {
        let mut more = false;
        for (g, f) in low.funcs.iter_enumerated() {
            if !looking[g] && looks(f, &looking) {
                looking[g] = true;
                more = true;
            }
        }
        if !more {
            return looking;
        }
    }
}

/// Moves reads over calls in the same block, with what is found by them alone: `List.length r.items`
/// after `r` changed has to wait no more than `r.items` does. So does `mark r`, if `mark` only looks
/// at `r`.
fn within(f: &mut Func, looking: &IndexVec<FuncId, bool>, layouts: &Layouts) {
    let from = read_of(f);
    // What is bound between the call and the statement looked at, and what was moved.
    let mut late = vec![usize::MAX; f.vars.len()];
    let mut moved = vec![usize::MAX; f.vars.len()];
    let mut turn = 0;
    for b in (0..f.blocks.len()).map(BlockId::from_usize) {
        let range = f.blocks[b].stmts.as_usize();
        let (start, end) = (range.start, range.end);
        let mut at = start;
        while at < end {
            if let Some(args) = given(f.stmts[at]) {
                turn += 1;
                let objects: Vec<VarId> = (args.of(&f.atoms).iter())
                    .flat_map(|&a| if let Atom::Var(v) = a { [Some(v), from[v.index()]] } else { [None; 2] })
                    .flatten()
                    .filter(|&v| layouts[f.vars[v].layout] == Layout::Ptr)
                    .collect();
                if let Stmt::Let { var, .. } = f.stmts[at] {
                    late[var.index()] = turn;
                }
                for i in at + 1..end {
                    let Stmt::Let { var, op } = f.stmts[i] else { continue };
                    let (mut ready, mut found) = (true, false);
                    each_var(f, f.stmts[i], |v| {
                        ready &= late[v.index()] != turn;
                        found |= moved[v.index()] == turn;
                    });
                    let moves = ready
                        && match op {
                            Op::Field(Atom::Var(of), _) => found || objects.contains(&of),
                            Op::Result(..) => found,
                            Op::Prim(p, _) => {
                                found && p.info().pure && !p.consumes() && layouts[f.vars[var].layout] != Layout::Ptr
                            }
                            Op::Call(g, args) => {
                                looking[g]
                                    && (found
                                        || f.atoms(args).iter().any(|&a| matches!(a, Atom::Var(v) if objects.contains(&v))))
                            }
                            _ => false,
                        };
                    if !moves {
                        late[var.index()] = turn;
                        continue;
                    }
                    moved[var.index()] = turn;
                    f.stmts[at..=i].rotate_right(1);
                    // A block that saw the call but not the read sees both.
                    for block in f.blocks.iter_mut() {
                        if let Some((p, seen)) = &mut block.scope
                            && *p == b
                            && (at - start + 1..=i - start).contains(&(*seen as usize))
                        {
                            *seen += 1;
                        }
                    }
                    at += 1;
                }
            }
            at += 1;
        }
    }
}

/// A place in a function: before statement `.1` of block `.0`, counted from the block's first.
type At = (BlockId, usize);

/// What a function does with an object.
#[derive(Default)]
struct Object {
    /// The reads of its fields.
    reads: Vec<Read>,
    /// Every other use.
    others: Vec<At>,
    /// Where something is given one of its fields that is a pointer.
    given: Vec<At>,
    /// Where something is given the object.
    passed: Vec<At>,
    /// A read that is right only where the object's constructor is known.
    unsure: bool,
}

/// Moves reads over calls in other blocks.
fn across(f: &mut Func, layouts: &Layouts) {
    let from = read_of(f);
    let mut objects: HashMap<VarId, Object> = HashMap::default();
    let mut order = Vec::new();
    for b in (0..f.blocks.len()).map(BlockId::from_usize) {
        for (i, &s) in f.stmts(b).iter().enumerate() {
            for &a in given(s).map_or(&[][..], |args| f.atoms(args)) {
                if let Atom::Var(v) = a
                    && layouts[f.vars[v].layout] == Layout::Ptr
                {
                    objects.entry(v).or_default().passed.push((b, i));
                    order.push(v);
                    if let Some(of) = from[v.index()] {
                        objects.entry(of).or_default().given.push((b, i));
                        order.push(of);
                    }
                }
            }
        }
    }
    if objects.is_empty() || f.blocks.len() == 1 {
        return;
    }
    order.dedup();
    for b in (0..f.blocks.len()).map(BlockId::from_usize) {
        for (i, &s) in f.stmts(b).iter().enumerate() {
            if let Stmt::Let { var, op: Op::Field(Atom::Var(of), place) } = s {
                if let Some(o) = objects.get_mut(&of) {
                    o.reads.push(((b, i), var, place.slot));
                    o.unsure |= !place.sure;
                }
                continue;
            }
            each_var(f, s, |v| {
                if let Some(o) = objects.get_mut(&v) {
                    o.others.push((b, i));
                }
            });
        }
        let end = f.stmts(b).len();
        let mut last = |a: Atom| {
            if let Atom::Var(v) = a
                && let Some(o) = objects.get_mut(&v)
            {
                o.others.push((b, end));
            }
        };
        match f.blocks[b].end {
            End::Return(args) | End::Jump(_, args) => f.atoms(args).iter().for_each(|&a| last(a)),
            End::Switch { on, .. } => last(on),
        }
    }
    let mut moves = Moves::default();
    for of in order {
        let Some(o) = objects.remove(&of).filter(|o| !o.unsure && !o.reads.is_empty()) else { continue };
        let parted = o.given.iter().find_map(|&at| parting(f, at, &o));
        let Some((to, reads)) = parted.or_else(|| o.passed.iter().find_map(|&at| last_use(f, at, &o)))
        else {
            continue;
        };
        let mut kept: Vec<(u32, VarId)> = Vec::new();
        for (at, var, slot) in reads {
            moves.gone.insert(at, ());
            match kept.iter().find(|&&(s, _)| s == slot) {
                Some(&(_, first)) => _ = moves.same.insert(var, first),
                None => {
                    kept.push((slot, var));
                    let range = f.blocks[at.0].stmts.as_usize();
                    moves.come.entry(to).or_default().push(f.stmts[range.start + at.1]);
                }
            }
        }
    }
    moves.apply(f);
}

/// A read of a field: where, the variable, and the field's slot.
type Read = (At, VarId, u32);

/// Where to read what is left to read of `o`, one of whose fields something is given at `at`: the
/// last place on the way to `at` and to every read in the blocks after its. With it the reads from
/// there on. None if there is nothing left to read, or if `o` is used as a whole after that place.
fn parting(f: &Func, at: At, o: &Object) -> Option<(At, Vec<Read>)> {
    let after = after(f, at.0);
    let to = meeting(f, at, o.reads.iter().filter(|(read, ..)| after[read.0.index()]))?;
    let under = |at: At| over(f, at).any(|(b, i)| b == to.0 && i >= to.1);
    let whole = o.others.iter().any(|&at| under(at));
    (!whole).then(|| (to, o.reads.iter().filter(|(at, ..)| under(*at)).copied().collect()))
}

/// The same for `o` itself given to something at `at`, if after that only its fields are read, with
/// the reads after it.
fn last_use(f: &Func, at: At, o: &Object) -> Option<(At, Vec<Read>)> {
    let after = after(f, at.0);
    let is_after = |(b, i): At| after[b.index()] || (b == at.0 && i > at.1);
    if o.others.iter().any(|&at| is_after(at)) {
        return None;
    }
    let reads: Vec<Read> = o.reads.iter().filter(|(at, ..)| is_after(*at)).copied().collect();
    if reads.iter().all(|(read, ..)| read.0 == at.0) {
        return None;
    }
    Some((meeting(f, at, reads.iter())?, reads))
}

/// The blocks control can go to from `b`, by block.
fn after(f: &Func, b: BlockId) -> Vec<bool> {
    let mut after = vec![false; f.blocks.len()];
    let mut left = vec![b];
    while let Some(b) = left.pop() {
        for to in f.successors(b).filter(|&to| to != BlockId::ENTRY) {
            if !std::mem::replace(&mut after[to.index()], true) {
                left.push(to);
            }
        }
    }
    after
}

/// The last place on the way to `at` and to all of `reads`, if there are any.
fn meeting<'r>(f: &Func, at: At, reads: impl Iterator<Item = &'r Read>) -> Option<At> {
    let mut to: Option<At> = None;
    for &(read, ..) in reads {
        let mut both = over(f, to.unwrap_or(at)).filter_map(|(b, i)| {
            over(f, read).find(|&(c, _)| c == b).map(|(_, j)| (b, i.min(j)))
        });
        to = Some(both.next().expect("every block is in the entry"));
    }
    to
}

/// A place, then where the block it is in is declared, and so on up to the entry.
fn over(f: &Func, at: At) -> impl Iterator<Item = At> + '_ {
    std::iter::successors(Some(at), |&(b, _)| f.blocks[b].scope.map(|(p, seen)| (p, seen as usize)))
}

/// What is to change in a function, by the places its statements have now.
#[derive(Default)]
struct Moves {
    gone: HashMap<At, ()>,
    come: HashMap<At, Vec<Stmt>>,
    /// Variables that read what another reads too.
    same: HashMap<VarId, VarId>,
}

impl Moves {
    fn apply(self, f: &mut Func) {
        if self.gone.is_empty() {
            return;
        }
        let mut stmts = Vec::with_capacity(f.stmts.len());
        // For each block, how many statements each of its prefixes has now.
        let mut seen: Vec<Vec<u32>> = Vec::with_capacity(f.blocks.len());
        for b in (0..f.blocks.len()).map(BlockId::from_usize) {
            let start = stmts.len();
            let old = f.stmts(b);
            let mut prefix = Vec::with_capacity(old.len() + 1);
            for i in 0..=old.len() {
                stmts.extend(self.come.get(&(b, i)).into_iter().flatten().copied());
                prefix.push((stmts.len() - start) as u32);
                if i < old.len() && !self.gone.contains_key(&(b, i)) {
                    stmts.push(old[i]);
                }
            }
            seen.push(prefix);
            f.blocks[b].stmts = Range::new(start as u32, (stmts.len() - start) as u32);
        }
        for block in f.blocks.iter_mut() {
            if let Some((p, n)) = &mut block.scope {
                *n = seen[p.index()][*n as usize];
            }
        }
        f.stmts = stmts;
        if !self.same.is_empty() {
            self.rename(f);
        }
    }

    fn rename(&self, f: &mut Func) {
        let new = |a: &mut Atom| {
            if let Atom::Var(v) = a
                && let Some(&first) = self.same.get(v)
            {
                *v = first;
            }
        };
        f.atoms.iter_mut().for_each(new);
        for s in &mut f.stmts {
            match s {
                Stmt::Let { op, .. } => alone(op).into_iter().flatten().for_each(new),
                Stmt::Store { value, .. } => new(value),
                Stmt::Pass { at, .. } => new(at),
                Stmt::Dup(_) | Stmt::Drop(_) | Stmt::Free(_) => {}
            }
        }
        for b in f.blocks.iter_mut() {
            if let End::Switch { on, .. } = &mut b.end {
                new(on);
            }
        }
    }
}

/// The operands of `op` that are not in a range.
fn alone(op: &mut Op) -> [Option<&mut Atom>; 3] {
    match op {
        Op::Item { block, at, .. } | Op::Out { block, at, .. } => [Some(block), Some(at), None],
        Op::Next(_, a, b) | Op::After(a, b) | Op::Lend(a, b) | Op::More(a, b) => [Some(a), Some(b), None],
        Op::Seek(a, b, c) => [Some(a), Some(b), Some(c)],
        Op::Apply(a, _) | Op::Field(a, _) | Op::Tag(a, _) | Op::Sole(a) | Op::Filled(a) => [Some(a), None, None],
        Op::Prim(..)
        | Op::Call(..)
        | Op::Result(..)
        | Op::Cons(..)
        | Op::Add(..)
        | Op::Built(_)
        | Op::Set(..)
        | Op::Push(..)
        | Op::Append(..)
        | Op::Put(..)
        | Op::Cut(_)
        | Op::Closure(..)
        | Op::Con(..)
        | Op::Take(..)
        | Op::Reuse { .. }
        | Op::Root
        | Op::Slot(..)
        | Op::Global(_)
        | Op::Fail => [None, None, None],
    }
}

/// Every variable `s` uses.
fn each_var(f: &Func, s: Stmt, mut used: impl FnMut(VarId)) {
    let mut atom = |a: Atom| {
        if let Atom::Var(v) = a {
            used(v);
        }
    };
    match s {
        Stmt::Let { mut op, .. } => {
            alone(&mut op).into_iter().flatten().for_each(|a| atom(*a));
            match op {
                Op::Prim(_, a)
                | Op::Call(_, a)
                | Op::Cons(_, a)
                | Op::Add(_, a)
                | Op::Built(a)
                | Op::Set(_, a)
                | Op::Push(_, a)
                | Op::Append(_, a)
                | Op::Put(_, a)
                | Op::Cut(a)
                | Op::Apply(_, a)
                | Op::Closure(_, a)
                | Op::Con(_, a) => f.atoms(a).iter().for_each(|&a| atom(a)),
                Op::Take(v, a) | Op::Reuse { token: v, fields: a, .. } => {
                    f.atoms(a).iter().for_each(|&a| atom(a));
                    used(v);
                }
                Op::Result(v, _) | Op::Slot(v, _) => used(v),
                Op::Item { .. }
                | Op::Next(..)
                | Op::After(..)
                | Op::Seek(..)
                | Op::Lend(..)
                | Op::More(..)
                | Op::Out { .. }
                | Op::Field(..)
                | Op::Tag(..)
                | Op::Sole(_)
                | Op::Root
                | Op::Filled(_)
                | Op::Global(_)
                | Op::Fail => {}
            }
        }
        Stmt::Store { slot, value } => {
            atom(value);
            used(slot);
        }
        Stmt::Pass { block, at, kept, .. } => {
            f.atoms(kept).iter().for_each(|&a| atom(a));
            atom(at);
            used(block);
        }
        Stmt::Dup(v) | Stmt::Drop(v) | Stmt::Free(v) => used(v),
    }
}
