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
//!
//! A call that only looks at the object, `mark parser` after `parser` went on, is moved like a read. If the reads
//! are right for one constructor alone, they move no further than where one of it was read. A call that may
//! walk a list is not moved to where its result may not be needed.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Idx, IndexVec, Range};
use nuni_core::{Layout, Layouts, Prim};
use nuni_low::{Atom, Block, BlockId, End, Func, FuncId, Low, Op, Place, Stmt, VarId};

/// The most statements of a call moved to where it is made though what needs it may not come.
const SMALL: usize = 60;

/// Moves the reads of `low`, not yet counted, up over such calls. Debug builds check the result
/// (B-I3).
pub fn early(low: &mut Low) {
    let looking = looking(low);
    let small = low.funcs.iter().map(|f| f.stmts.len() <= SMALL).collect();
    let quick = quick(low, &looking);
    for f in low.funcs.iter_mut() {
        across(f, &Calls { looking: &looking, small: &small, quick: &quick }, &low.layouts);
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

/// The object `a` is, if it is one, the one it was read of, the one that was read of, and so on.
fn holders(from: &[Option<VarId>], a: Atom) -> impl Iterator<Item = VarId> {
    let first = if let Atom::Var(v) = a { Some(v) } else { None };
    std::iter::successors(first, |v| from[v.index()])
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

/// Those of `looking` that take little time whatever they are given.
fn quick(low: &Low, looking: &IndexVec<FuncId, bool>) -> IndexVec<FuncId, bool> {
    let mut quick = looking.clone();
    loop {
        let mut same = true;
        for (g, f) in low.funcs.iter_enumerated() {
            let is_slow = |s: &Stmt| match *s {
                Stmt::Let { op: Op::Call(h, _), .. } => !quick[h],
                Stmt::Let { op: Op::Prim(p, _), .. } => !p.is_light(),
                s => walks(s),
            };
            if quick[g] && f.stmts.iter().any(is_slow) {
                (quick[g], same) = (false, false);
            }
        }
        if same {
            return quick;
        }
    }
}

/// Whether `s` may go through all the blocks of a list.
fn walks(s: Stmt) -> bool {
    matches!(s, Stmt::Let { op: Op::Prim(Prim::ListLength, _) | Op::Seek(..), .. })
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
                    .flat_map(|&a| holders(&from, a))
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
                    let holds = |args: Range<Atom>| f.atoms(args).iter().any(|&a| matches!(a, Atom::Var(v) if objects.contains(&v)));
                    let moves = ready
                        && match op {
                            Op::Field(Atom::Var(of), _) => found || objects.contains(&of),
                            Op::Result(..) => found,
                            Op::Prim(p, args) => {
                                (found || holds(args)) && p.info().pure && !p.consumes() && layouts[f.vars[var].layout] != Layout::Ptr
                            }
                            Op::Call(g, args) => looking[g] && (found || holds(args)),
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
    /// The calls and light operations that only look at it.
    looks: Vec<(At, VarId)>,
    /// Every other use.
    others: Vec<At>,
    /// Where something is given one of its fields that is a pointer.
    given: Vec<At>,
    /// Where something is given the object.
    passed: Vec<At>,
}

/// A read of a field.
#[derive(Clone, Copy)]
struct Read {
    at: At,
    var: VarId,
    place: Place,
}

/// Where what is left to do with an object moves to, and that.
struct Move {
    to: At,
    reads: Vec<Read>,
    looks: Vec<(At, VarId)>,
}

/// What is known of the functions called.
struct Calls<'a> {
    looking: &'a IndexVec<FuncId, bool>,
    small: &'a IndexVec<FuncId, bool>,
    quick: &'a IndexVec<FuncId, bool>,
}

impl Calls<'_> {
    /// The variable `s` binds, if it is a small call or a light operation that only looks at what it is given.
    fn look(&self, s: Stmt) -> Option<VarId> {
        match s {
            Stmt::Let { var, op: Op::Call(g, _) } if self.looking[g] && self.small[g] => Some(var),
            Stmt::Let { var, op: Op::Prim(p, _) } if p.is_light() || p == Prim::ListLength => Some(var),
            _ => None,
        }
    }

    /// Whether what is at `at`, which only looks, may be done at `to`: it is needed however `f` goes on from there,
    /// or it costs little and what it looks at is there. A list may have as many blocks as elements, and is walked to
    /// find how long it is.
    fn may_go(&self, f: &Func, at: At, to: At, layouts: &Layouts) -> bool {
        let s = f.stmts(at.0)[at.1];
        let is_quick = match s {
            Stmt::Let { op: Op::Call(g, _), .. } => self.quick[g],
            _ => !walks(s),
        };
        is_certain(f, to.0, at.0) || {
            let mut all = is_quick;
            each_var(f, s, |v| all = all && (layouts[f.vars[v].layout] != Layout::Ptr || is_there(f, v, to)));
            all
        }
    }
}

/// Whether `v`, a pointer, is surely one at `to`: it was made, or looked into, on the way. What holds a part of a sum
/// is nothing until it is decided that the value has the part.
fn is_there(f: &Func, v: VarId, to: At) -> bool {
    over(f, to).any(|(b, n)| {
        f.stmts(b)[..n].iter().any(|s| match *s {
            Stmt::Let { op: Op::Field(of, _) | Op::Tag(of, _), .. } if of == Atom::Var(v) => true,
            Stmt::Let { var, op: Op::Con(..) | Op::Closure(..) | Op::Cons(..) | Op::Set(..) | Op::Push(..) | Op::Append(..) } => var == v,
            _ => false,
        })
    })
}

/// Whether control gets from `b` to `to` whatever is decided on the way.
fn is_certain(f: &Func, b: BlockId, to: BlockId) -> bool {
    let mut left = vec![b];
    let mut seen = vec![false; f.blocks.len()];
    while let Some(b) = left.pop() {
        if b == to || std::mem::replace(&mut seen[b.index()], true) {
            continue;
        }
        let before = left.len();
        left.extend(f.successors(b));
        if left.len() == before || left[before..].contains(&BlockId::ENTRY) {
            return false;
        }
    }
    true
}

/// Moves reads over calls in other blocks.
fn across(f: &mut Func, calls: &Calls, layouts: &Layouts) {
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
                    for of in holders(&from, a).skip(1) {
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
                    o.reads.push(Read { at: (b, i), var, place });
                }
                continue;
            }
            let look = calls.look(s);
            each_var(f, s, |v| {
                if let Some(o) = objects.get_mut(&v) {
                    match look {
                        Some(var) => o.looks.push(((b, i), var)),
                        None => o.others.push((b, i)),
                    }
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
    let bound = bound(f);
    let mut moves = Moves::default();
    for of in order {
        let Some(mut o) = objects.remove(&of) else { continue };
        // Each arm of a decision may give something else away.
        let given = std::mem::take(&mut o.given).into_iter().map(|at| (true, at));
        let passed = std::mem::take(&mut o.passed).into_iter().map(|at| (false, at));
        for (is_part, at) in given.chain(passed) {
            let found = if is_part { parting(f, at, &o) } else { last_use(f, at, &o) };
            let Some(Move { to, reads, looks }) = found.filter(|m| right(f, calls, at, m, &o, &bound, layouts)) else { continue };
            o.reads.retain(|r| reads.iter().all(|m| m.at != r.at));
            o.looks.retain(|l| looks.iter().all(|m| m.0 != l.0));
            let mut kept: Vec<(u32, VarId)> = Vec::new();
            // What is moved, in order, and all that is known there then.
            let (mut go, mut there) = (Vec::new(), HashMap::default());
            for Read { at, var, place } in reads {
                there.insert(var, ());
                match kept.iter().find(|&&(s, _)| s == place.slot) {
                    Some(&(_, first)) => {
                        moves.same.insert(var, first);
                        moves.gone.insert(at, None);
                    }
                    None => {
                        kept.push((place.slot, var));
                        go.push(at);
                    }
                }
            }
            for (at, var) in looks {
                there.insert(var, ());
                go.extend(with_results(f, at, var));
            }
            // And what only looks at those, such as the length of a list read: the list is held until then.
            let mut last = usize::MAX;
            while last != there.len() {
                last = there.len();
                for b in (0..f.blocks.len()).map(BlockId::from_usize) {
                    for (i, &s) in f.stmts(b).iter().enumerate() {
                        let Some(var) = calls.look(s).filter(|v| !there.contains_key(v)) else { continue };
                        let (mut all, mut some) = (true, false);
                        each_var(f, s, |v| {
                            let is_there = there.contains_key(&v);
                            some |= is_there && layouts[f.vars[v].layout] == Layout::Ptr;
                            all &= is_there || is_before(f, bound[v.index()], to);
                        });
                        if all && some && calls.may_go(f, (b, i), to, layouts) {
                            there.insert(var, ());
                            go.extend(with_results(f, (b, i), var));
                        }
                    }
                }
            }
            for at in go {
                // What looks at two objects goes to the first of the two places: all it needs is there, and what
                // needs it may go there too.
                match moves.gone.get(&at) {
                    Some(&Some(old)) if is_before(f, old, to) => continue,
                    Some(&Some(old)) => {
                        let come = moves.come.get_mut(&old).expect("where it was moved to");
                        come.retain(|&(from, _)| from != at);
                    }
                    Some(None) => unreachable!("a field is read of one object"),
                    None => {}
                }
                moves.gone.insert(at, Some(to));
                moves.come.entry(to).or_default().push((at, f.stmts(at.0)[at.1]));
            }
        }
    }
    moves.apply(f);
}

/// Where each variable is bound.
fn bound(f: &Func) -> Vec<At> {
    let mut bound = vec![(BlockId::ENTRY, 0); f.vars.len()];
    for b in (0..f.blocks.len()).map(BlockId::from_usize) {
        f.params(b).iter().for_each(|&p| bound[p.index()] = (b, 0));
        for (i, s) in f.stmts(b).iter().enumerate() {
            if let Stmt::Let { var, .. } = *s {
                bound[var.index()] = (b, i + 1);
            }
        }
    }
    bound
}

/// The place `at` of the call `var` and those of its other results.
fn with_results(f: &Func, (b, i): At, var: VarId) -> impl Iterator<Item = At> + use<> {
    let results = f.stmts(b)[i + 1..].iter();
    let results = results.take_while(|s| matches!(s, Stmt::Let { op: Op::Result(of, _), .. } if *of == var));
    (i..=i + results.count()).map(move |i| (b, i))
}

/// Whether what is at `at` is there at `to`.
fn is_before(f: &Func, (b, i): At, to: At) -> bool {
    over(f, to).any(|(c, j)| b == c && i <= j)
}

/// Whether all of `m` may be done where it moves to: what is read is there, as a field of the same constructor
/// was read on the way, and so is all that the calls are given. A list is walked where that may not be needed only
/// for what is given the list at `at` to change: held until later, it would be copied, which takes longer.
fn right(f: &Func, calls: &Calls, at: At, m: &Move, o: &Object, bound: &[At], layouts: &Layouts) -> bool {
    let before = |at: At| is_before(f, at, m.to);
    let known = |r: &Read| r.place.sure || o.reads.iter().any(|q| q.place.shape.tag == r.place.shape.tag && before((q.at.0, q.at.1 + 1)));
    let given = |&((b, i), _): &(At, VarId)| {
        let mut all = true;
        each_var(f, f.stmts(b)[i], |v| all &= before(bound[v.index()]) || m.reads.iter().any(|r| r.var == v));
        all
    };
    // The list changed is the first operand; what is added to it, or put in it, stays as it is.
    let changed = match f.stmts(at.0)[at.1] {
        Stmt::Let { op: Op::Set(_, args) | Op::Push(_, args) | Op::Append(_, args), .. } => f.atoms(args).first(),
        _ => None,
    };
    let is_length = |(b, i): At| match f.stmts(b)[i] {
        Stmt::Let { op: Op::Prim(Prim::ListLength, args), .. } => f.atoms(args).first() == changed,
        _ => false,
    };
    let may_go = |at_look: At| {
        changed.is_some() && is_length(at_look) && is_certain(f, m.to.0, at.0) || calls.may_go(f, at_look, m.to, layouts)
    };
    m.reads.iter().all(known) && m.looks.iter().all(given) && m.looks.iter().all(|l| may_go(l.0))
}

/// Where to read what is left to read of `o`, one of whose fields something is given at `at`: the
/// last place on the way to `at` and to every read in the blocks after its. With it the reads from
/// there on. None if there is nothing left to read, or if `o` is used as a whole after that place.
fn parting(f: &Func, at: At, o: &Object) -> Option<Move> {
    let after = after(f, at.0);
    let to = meeting(f, at, o.places().filter(|read| after[read.0.index()]))?;
    let under = |at: At| over(f, at).any(|(b, i)| b == to.0 && i >= to.1);
    let whole = o.others.iter().any(|&at| under(at));
    (!whole).then(|| o.moved(to, under))
}

/// The same for `o` itself given to something at `at`, if after that only its fields are read, with
/// the reads after it.
fn last_use(f: &Func, at: At, o: &Object) -> Option<Move> {
    let after = after(f, at.0);
    let is_after = |(b, i): At| after[b.index()] || (b == at.0 && i > at.1);
    if o.others.iter().any(|&at| is_after(at)) || o.places().filter(|&at| is_after(at)).all(|read| read.0 == at.0) {
        return None;
    }
    Some(o.moved(meeting(f, at, o.places().filter(|&at| is_after(at)))?, is_after))
}

impl Object {
    /// Where its fields are read or it is looked at.
    fn places(&self) -> impl Iterator<Item = At> + '_ {
        self.reads.iter().map(|r| r.at).chain(self.looks.iter().map(|&(at, _)| at))
    }

    /// Those of them that `which` says, to be moved to `to`.
    fn moved(&self, to: At, which: impl Fn(At) -> bool) -> Move {
        let reads = self.reads.iter().filter(|r| which(r.at)).copied().collect();
        Move { to, reads, looks: self.looks.iter().filter(|&&(at, _)| which(at)).copied().collect() }
    }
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
fn meeting(f: &Func, at: At, reads: impl Iterator<Item = At>) -> Option<At> {
    let mut to: Option<At> = None;
    for read in reads {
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
    /// Where each statement moved was, with where it goes, if anywhere.
    gone: HashMap<At, Option<At>>,
    /// What comes to a place, in order, with where it was.
    come: HashMap<At, Vec<(At, Stmt)>>,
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
                stmts.extend(self.come.get(&(b, i)).into_iter().flatten().map(|&(_, s)| s));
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
