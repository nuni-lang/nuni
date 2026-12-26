//! Reuse of memory in place, over counted Low (Reinking, Xie, de Moura and Leijen, "Perceus:
//! Garbage Free Reference Counting with Reuse", PLDI 2021: drop specialization and reuse
//! analysis), across calls too.
//!
//! A `case` reads an object's fields, gives each it keeps a reference, then drops the object.
//! When the drop is of the last reference those counts cancel out, so the drop and the `dup`s
//! of its fields become one [`Op::Take`]: an object no one else holds gives its fields away as
//! they are, uncounted, and leaves its memory, a *token*; any other is counted as before, and
//! leaves none.
//!
//! A list no one else holds gives an element away in the same way ([`Stmt::Pass`]), but keeps its
//! block, which is freed after its last element.
//!
//! The next object made on the way whose fields are as many is made in the token's memory
//! ([`Op::Reuse`]), so a `map` over a list no one else holds writes the list in place and
//! allocates nothing. If this function makes none, the token goes with a call of one that makes
//! such an object whatever way it goes ([`Func::tokens`]), as rebalancing a tree does with the
//! nodes above an insertion. A way that has no use for the token frees it where it parts from
//! those that have ([`Stmt::Free`]).
//!
//! Functions are done callees first, so what a callee still makes from new memory is known; one
//! in a loop of calls is taken to make nothing until it is done. Which callees are given tokens is
//! known at the end, when each such parameter is placed in its function as a take's token is.

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{Idx, IndexVec, NO_NAME, Range};
use nuni_core::{Layout, LayoutId};
use nuni_low::{Atom, BlockId, Cell, End, Func, FuncId, Low, Op, Shape, Stmt, Var, VarId};

/// Reuses memory in every function of counted `low`. Debug builds check the result (B-I3, B-I6).
pub fn reuse(low: &mut Low) {
    let ptr = low.layouts.intern(Layout::Ptr);
    let mut plans: IndexVec<FuncId, Plan> = low.funcs.iter().map(|_| Plan::default()).collect();
    let mut given: Vec<(FuncId, u32)> = Vec::new();
    for g in callees_first(low) {
        let mut plan = std::mem::take(&mut plans[g]);
        let mut r = Reuse::new(&mut low.funcs[g], &mut plan, &plans, &mut given, ptr);
        for b in 0..r.f.blocks.len() {
            r.block(BlockId::from_usize(b));
        }
        r.plan.makes = r.makes();
        plans[g] = plan;
    }
    // Each callee's parameters for the tokens it is given; placing one may give another.
    while let Some((g, size)) = given.pop() {
        if plans[g].tokens.iter().any(|&(n, _)| n == size) {
            continue;
        }
        let mut plan = std::mem::take(&mut plans[g]);
        let mut r = Reuse::new(&mut low.funcs[g], &mut plan, &plans, &mut given, ptr);
        let token = r.token();
        r.plan.tokens.push((size, token));
        let unused = !r.place((BlockId::ENTRY, 0), token, size, None);
        debug_assert!(!unused, "a function given a token has a use for it");
        plans[g] = plan;
    }
    let sizes: IndexVec<FuncId, Vec<u32>> =
        plans.iter().map(|p| p.tokens.iter().map(|&(n, _)| n).collect()).collect();
    for (f, plan) in low.funcs.iter_mut().zip(plans.iter_mut()) {
        rebuild(f, std::mem::take(plan), &sizes);
    }
    #[cfg(debug_assertions)]
    if let Err(e) = nuni_low::check_ownership(low) {
        panic!("reuse broke B-I3 or B-I6: {:?}", &e[..e.len().min(3)]);
    }
}

/// The functions of `low`, each after those it calls but where they call each other.
fn callees_first(low: &Low) -> Vec<FuncId> {
    let calls = |g: FuncId| -> Vec<FuncId> {
        let call = |s: &Stmt| match *s {
            Stmt::Let { op: Op::Call(h, _), .. } => Some(h),
            _ => None,
        };
        low.funcs[g].stmts.iter().filter_map(call).collect()
    };
    let mut order = Vec::with_capacity(low.funcs.len());
    let mut seen = vec![false; low.funcs.len()];
    for start in 0..low.funcs.len() {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let start = FuncId::from_usize(start);
        let mut stack = vec![(start, calls(start))];
        while let Some((g, rest)) = stack.last_mut() {
            match rest.pop() {
                Some(h) if std::mem::replace(&mut seen[h.index()], true) => {}
                Some(h) => stack.push((h, calls(h))),
                None => {
                    order.push(*g);
                    stack.pop();
                }
            }
        }
    }
    order
}

/// A statement's place: its block and its number there, one past the last being the block's end.
type At = (BlockId, usize);

/// What is to change in a function, by the places its statements have now.
#[derive(Default)]
struct Plan {
    /// What replaces a statement.
    edits: HashMap<At, Vec<Stmt>>,
    /// The tokens freed as a block starts, and before it ends.
    first: HashMap<BlockId, Vec<VarId>>,
    last: HashMap<BlockId, Vec<VarId>>,
    /// The constructors given a token.
    made: HashSet<At>,
    /// The tokens given with each call, by size.
    calls: HashMap<At, Vec<(u32, VarId)>>,
    /// The parameters for tokens, by size.
    tokens: Vec<(u32, VarId)>,
    /// The sizes of objects the function makes from new memory whatever way it goes.
    makes: Vec<u32>,
}

/// The pass over one function.
struct Reuse<'f> {
    f: &'f mut Func,
    plan: &'f mut Plan,
    /// The other functions' plans; this one's is empty there.
    plans: &'f IndexVec<FuncId, Plan>,
    /// The functions given tokens, and their sizes.
    given: &'f mut Vec<(FuncId, u32)>,
    ptr: LayoutId,
    /// The blocks in [`Func::forward`]'s order, and each one's place in it.
    order: Vec<BlockId>,
    position: Vec<usize>,
    /// The blocks going to each block.
    into: Vec<Vec<BlockId>>,
    /// What is read of each object, anywhere.
    reads: HashMap<VarId, Vec<(VarId, Op)>>,
}

/// What a block of statements reads of a list's first element.
#[derive(Default)]
struct Element {
    /// Its position.
    at: Option<Atom>,
    /// Its words, by slot.
    words: Vec<(u32, VarId)>,
    /// The block of what follows it, and what the elements are like.
    next: Option<(VarId, Cell)>,
}

/// The first use of a token in a run of statements.
#[derive(Clone, Copy)]
enum Use {
    /// The constructor at this place.
    Con(usize),
    /// The call at this place, of a function that always has a use for it.
    Call(usize, FuncId),
}

impl<'f> Reuse<'f> {
    fn new(
        f: &'f mut Func,
        plan: &'f mut Plan,
        plans: &'f IndexVec<FuncId, Plan>,
        given: &'f mut Vec<(FuncId, u32)>,
        ptr: LayoutId,
    ) -> Self {
        let order = f.forward().expect("B-I3: control loops only through the entry");
        let mut position = vec![0; f.blocks.len()];
        let mut into = vec![Vec::new(); f.blocks.len()];
        for (i, &b) in order.iter().enumerate() {
            position[b.index()] = i;
            for to in f.successors(b) {
                into[to.index()].push(b);
            }
        }
        let mut reads: HashMap<VarId, Vec<(VarId, Op)>> = HashMap::default();
        for s in &f.stmts {
            if let Stmt::Let { var, op } = *s
                && let Op::Field(Atom::Var(of), _) | Op::Item { block: Atom::Var(of), .. } | Op::Next(_, Atom::Var(of), _) = op
            {
                reads.entry(of).or_default().push((var, op));
            }
        }
        Reuse { f, plan, plans, given, ptr, order, position, into, reads }
    }

    /// Takes apart what block `b` drops.
    fn block(&mut self, b: BlockId) {
        // What was read in this block of each object.
        let mut read: HashSet<VarId> = HashSet::default();
        // Each variable's last `dup` with nothing consuming it since.
        let mut dups: HashMap<VarId, usize> = HashMap::default();
        for (i, s) in self.f.stmts(b).to_vec().into_iter().enumerate() {
            match s {
                Stmt::Dup(v) => {
                    dups.insert(v, i);
                    continue;
                }
                Stmt::Let { var, op: Op::Field(..) | Op::Item { .. } | Op::Next(..) } => {
                    read.insert(var);
                }
                Stmt::Drop(v) => {
                    if let Some((shape, fields)) = self.fields(v, &read, &dups) {
                        self.take((b, i), v, shape, &fields, &mut dups);
                    } else if let Some(element) = self.element(v, &read, &dups) {
                        self.pass((b, i), v, element, &mut dups);
                    }
                }
                _ => {}
            }
            self.consumed(s, |v| {
                dups.remove(&v);
            });
        }
    }

    /// The fields of `v` that are in `read`, this block's reads, or that were read before a decision and are
    /// in `dups`, by slot; and the shape of `v`.
    fn fields(&self, v: VarId, read: &HashSet<VarId>, dups: &HashMap<VarId, usize>) -> Option<(Shape, Vec<(u32, VarId)>)> {
        let of = self.reads.get(&v)?.iter().filter_map(|&(var, op)| match op {
            Op::Field(_, place) => Some((var, place)),
            _ => None,
        });
        let here = of.clone().find(|(var, _)| read.contains(var));
        let shape = here.or_else(|| of.clone().find(|(var, place)| place.sure && dups.contains_key(var)))?.1.shape;
        let known = of.filter(|(var, place)| place.shape == shape && (read.contains(var) || dups.contains_key(var)));
        Some((shape, known.map(|(var, place)| (place.slot, var)).collect()))
    }

    /// The same for the element read of `v`, a list's block.
    fn element(&self, v: VarId, read: &HashSet<VarId>, dups: &HashMap<VarId, usize>) -> Option<Element> {
        let mut element = Element::default();
        for &(var, op) in self.reads.get(&v)? {
            if !read.contains(&var) && !dups.contains_key(&var) {
                continue;
            }
            match op {
                Op::Item { at, slot, .. } => {
                    element.at = Some(at);
                    element.words.push((slot, var));
                }
                Op::Next(cell, _, at) => {
                    element.at = Some(at);
                    element.next = Some((var, cell));
                }
                _ => {}
            }
        }
        Some(element)
    }

    /// Calls `f` on each variable whose reference `s` consumes.
    fn consumed(&self, s: Stmt, mut f: impl FnMut(VarId)) {
        let mut atom = |a: Atom| {
            if let Atom::Var(v) = a {
                f(v);
            }
        };
        let atoms = match s {
            Stmt::Drop(v) => return atom(Atom::Var(v)),
            Stmt::Store { value, .. } => return atom(value),
            Stmt::Let { op, .. } => match op {
                Op::Call(_, args) | Op::Closure(_, args) | Op::Con(_, args) => args,
                Op::Cons(_, args) | Op::Add(_, args) | Op::Built(args) => args,
                Op::Set(_, args) | Op::Push(_, args) | Op::Append(_, args) => args,
                Op::Apply(func, args) => {
                    atom(func);
                    args
                }
                Op::Prim(p, args) if p.consumes() => args,
                _ => return,
            },
            Stmt::Dup(_) | Stmt::Free(_) | Stmt::Pass { .. } => return,
        };
        self.f.atoms(atoms).iter().copied().for_each(atom);
    }

    /// The drop at `at` of `v`, an object of `shape` whose `fields` were read, made a take.
    fn take(&mut self, at: At, v: VarId, shape: Shape, fields: &[(u32, VarId)], dups: &mut HashMap<VarId, usize>) {
        let mut taken = vec![Atom::Hole; shape.pointers as usize];
        for &(slot, field) in fields {
            if let Some(place @ Atom::Hole) = taken.get_mut(slot as usize)
                && let Some(dup) = dups.remove(&field)
            {
                *place = Atom::Var(field);
                self.plan.edits.insert((at.0, dup), Vec::new());
            }
        }
        let token = self.token();
        let fields = Range::push(&mut self.f.atoms, taken);
        let mut stmts = vec![Stmt::Let { var: token, op: Op::Take(v, fields) }];
        if !self.place((at.0, at.1 + 1), token, shape.fields, Some(shape)) {
            stmts.push(Stmt::Free(token));
        }
        self.plan.edits.insert(at, stmts);
    }

    /// The drop at `at` of `v`, a block an element of which was read, made a pass, if what follows
    /// the element is kept.
    fn pass(&mut self, at: At, v: VarId, element: Element, dups: &mut HashMap<VarId, usize>) {
        let Element { at: Some(place), words, next: Some((next, cell)) } = element else { return };
        let Some(dup) = dups.remove(&next) else { return };
        self.plan.edits.insert((at.0, dup), Vec::new());
        let mut kept = vec![Atom::Hole; cell.pointers as usize];
        for (slot, word) in words {
            if let Some(place @ Atom::Hole) = kept.get_mut(slot as usize)
                && let Some(dup) = dups.remove(&word)
            {
                *place = Atom::Var(word);
                self.plan.edits.insert((at.0, dup), Vec::new());
            }
        }
        kept.push(Atom::Var(next));
        let kept = Range::push(&mut self.f.atoms, kept);
        self.plan.edits.insert(at, vec![Stmt::Pass { block: v, at: place, cell, kept }]);
    }

    fn token(&mut self) -> VarId {
        self.f.vars.push(Var { name: NO_NAME, layout: self.ptr })
    }

    /// The statement of `b` from `from` on that is the first constructor of `size` fields no token
    /// is given yet.
    fn con(&self, b: BlockId, from: usize, size: u32) -> Option<Use> {
        let con = |(i, s): (usize, &Stmt)| {
            let fits = matches!(s, Stmt::Let { op: Op::Con(_, fields), .. } if fields.len == size);
            (fits && !self.plan.made.contains(&(b, i))).then_some(Use::Con(i))
        };
        self.f.stmts(b).iter().enumerate().skip(from).find_map(con)
    }

    /// The statement of `b` from `from` on that is the first call with a use for a token of `size`
    /// not given one yet.
    fn call(&self, b: BlockId, from: usize, size: u32) -> Option<Use> {
        let call = |(i, s): (usize, &Stmt)| match *s {
            Stmt::Let { op: Op::Call(g, _), .. } => {
                let has = self.plan.calls.get(&(b, i)).into_iter().flatten().any(|&(n, _)| n == size);
                (self.plans[g].makes.contains(&size) && !has).then_some(Use::Call(i, g))
            }
            _ => None,
        };
        self.f.stmts(b).iter().enumerate().skip(from).find_map(call)
    }

    /// Per size, whether every way from the entry makes an object of it from new memory, here or
    /// in a call.
    fn makes(&self) -> Vec<u32> {
        let mut sizes: Vec<u32> = Vec::new();
        for s in &self.f.stmts {
            match *s {
                Stmt::Let { op: Op::Con(_, fields), .. } => sizes.push(fields.len),
                Stmt::Let { op: Op::Call(g, _), .. } => sizes.extend(&self.plans[g].makes),
                _ => {}
            }
        }
        sizes.sort_unstable();
        sizes.dedup();
        sizes.retain(|&size| {
            let mut always = vec![false; self.f.blocks.len()];
            for &b in self.order.iter().rev() {
                let mut after = self.f.successors(b).peekable();
                always[b.index()] = self.con(b, 0, size).or_else(|| self.call(b, 0, size)).is_some()
                    || after.peek().is_some()
                        && after.all(|to| to != BlockId::ENTRY && always[to.index()]);
            }
            always[BlockId::ENTRY.index()]
        });
        sizes
    }

    /// Gives `token`, the memory of an object of `size` fields, and of `shape` if known, bound
    /// before statement `from.1` of block `from.0`, to what first has a use for it on each way
    /// from there, constructors of this function rather than calls, and frees it on the ways that
    /// have none. If none has, it does nothing, and says so.
    ///
    /// Ways that meet again agree: a block they meet in has the token only if each brings it, so
    /// where one has used it the others free it.
    fn place(&mut self, from: At, token: VarId, size: u32, shape: Option<Shape>) -> bool {
        let start = |b: BlockId| if b == from.0 { from.1 } else { 0 };
        let reached = self.reached(from.0);
        // Whether a constructor, or anything, has a use for it from each block on.
        let mut con: HashMap<BlockId, bool> = HashMap::default();
        let mut any: HashMap<BlockId, bool> = HashMap::default();
        // The next turn of the loop is no way on: the token ends with this one.
        let on = |to: BlockId, known: &HashMap<BlockId, bool>| {
            to != BlockId::ENTRY && known.get(&to).is_some_and(|&k| k)
        };
        let after = |f: &Func, b: BlockId, known: &HashMap<BlockId, bool>| {
            f.successors(b).any(|to| on(to, known))
        };
        for &b in reached.iter().rev() {
            let here = self.con(b, start(b), size).is_some();
            let cons = here || after(self.f, b, &con);
            let all = cons || self.call(b, start(b), size).is_some() || after(self.f, b, &any);
            // What the entry's own block has is before the token, on another turn of the loop.
            con.insert(b, cons);
            any.insert(b, all);
        }
        if !any[&from.0] {
            return false;
        }
        let mut held: HashSet<BlockId> = [from.0].into_iter().collect();
        for &b in &reached {
            if b != from.0 && !held.contains(&b) {
                // A block several ways meet in: all of them bring the token, or none does.
                let ways = self.into[b.index()].clone();
                let bring: Vec<BlockId> =
                    ways.iter().copied().filter(|w| self.brings(*w, b, &held)).collect();
                if bring.is_empty() {
                    continue;
                }
                if bring.len() < ways.len() {
                    for way in bring {
                        self.plan.last.entry(way).or_default().push(token);
                    }
                    continue;
                }
                held.insert(b);
            }
            let found = match self.con(b, start(b), size) {
                None if !after(self.f, b, &con) => self.call(b, start(b), size),
                found => found,
            };
            if let Some(found) = found {
                self.give((b, found), token, size, shape);
                held.remove(&b);
                continue;
            }
            match self.f.blocks[b].end {
                End::Switch { .. } => {
                    let arms: Vec<BlockId> = self.f.successors(b).collect();
                    for arm in arms {
                        if any[&arm] {
                            held.insert(arm);
                        } else {
                            self.plan.first.entry(arm).or_default().push(token);
                        }
                    }
                    held.remove(&b);
                }
                End::Jump(to, _) if on(to, &any) => {}
                End::Jump(..) | End::Return(_) => {
                    self.plan.last.entry(b).or_default().push(token);
                    held.remove(&b);
                }
            }
        }
        true
    }

    /// Whether `way` ends by bringing a token it holds to `b`.
    fn brings(&self, way: BlockId, b: BlockId, held: &HashSet<BlockId>) -> bool {
        held.contains(&way) && matches!(self.f.blocks[way].end, End::Jump(to, _) if to == b)
    }

    /// The blocks control goes to from `b`, itself first, before it loops, that see what `b`
    /// binds: in [`Func::forward`]'s order.
    fn reached(&self, b: BlockId) -> Vec<BlockId> {
        let mut seen: HashSet<BlockId> = [b].into_iter().collect();
        let mut stack = vec![b];
        while let Some(at) = stack.pop() {
            for to in self.f.successors(at) {
                if to != BlockId::ENTRY && self.within(to, b) && seen.insert(to) {
                    stack.push(to);
                }
            }
        }
        let mut reached: Vec<BlockId> = seen.into_iter().collect();
        reached.sort_unstable_by_key(|b| self.position[b.index()]);
        reached
    }

    /// Whether `b` is declared inside `outer`.
    fn within(&self, mut b: BlockId, outer: BlockId) -> bool {
        while b != outer {
            match self.f.blocks[b].scope {
                Some((p, _)) => b = p,
                None => return false,
            }
        }
        true
    }

    /// Gives `token` to a use of it.
    fn give(&mut self, (b, found): (BlockId, Use), token: VarId, size: u32, shape: Option<Shape>) {
        match found {
            Use::Con(i) => {
                let Stmt::Let { var, op: Op::Con(tag, fields) } = self.f.stmts(b)[i] else {
                    unreachable!("a constructor")
                };
                let pointers = self.f.atoms(fields).iter().filter(|&&a| self.pointer(a)).count();
                let same = |s: Shape| (s.tag, s.pointers) == (tag, pointers as u32);
                let header = !shape.is_some_and(same);
                self.plan.made.insert((b, i));
                let op = Op::Reuse { token, tag, fields, header };
                self.plan.edits.insert((b, i), vec![Stmt::Let { var, op }]);
            }
            Use::Call(i, g) => {
                self.plan.calls.entry((b, i)).or_default().push((size, token));
                self.given.push((g, size));
            }
        }
    }


    /// Whether `a`, an object's field, is pointer-like.
    fn pointer(&self, a: Atom) -> bool {
        match a {
            Atom::Var(v) => self.f.vars[v].layout == self.ptr,
            _ => a.layout(|_| unreachable!("not a variable")) == Layout::Ptr,
        }
    }
}

/// `f` with what `plan` changes, `sizes` being the sizes of the tokens each function takes.
fn rebuild(f: &mut Func, plan: Plan, sizes: &IndexVec<FuncId, Vec<u32>>) {
    let Plan { mut edits, first, last, calls, tokens, .. } = plan;
    let frees = |of: &HashMap<BlockId, Vec<VarId>>, b| -> Vec<Stmt> {
        of.get(&b).into_iter().flatten().map(|&t| Stmt::Free(t)).collect()
    };
    let mut stmts = Vec::with_capacity(f.stmts.len());
    let mut ranges = Vec::with_capacity(f.blocks.len());
    for b in (0..f.blocks.len()).map(BlockId::from_usize) {
        let start = stmts.len();
        stmts.extend(frees(&first, b));
        for (i, s) in f.stmts(b).to_vec().into_iter().enumerate() {
            match (edits.remove(&(b, i)), s) {
                (Some(new), _) => stmts.extend(new),
                (None, Stmt::Let { var, op: Op::Call(g, args) }) if !sizes[g].is_empty() => {
                    let with = calls.get(&(b, i));
                    let token = |&size: &u32| {
                        let given = with.into_iter().flatten().find(|&&(n, _)| n == size);
                        given.map_or(Atom::NoToken, |&(_, t)| Atom::Var(t))
                    };
                    let args: Vec<Atom> =
                        f.atoms(args).iter().copied().chain(sizes[g].iter().map(token)).collect();
                    let args = Range::push(&mut f.atoms, args);
                    stmts.push(Stmt::Let { var, op: Op::Call(g, args) });
                }
                (None, s) => stmts.push(s),
            }
        }
        stmts.extend(frees(&last, b));
        ranges.push(Range::since(start, &stmts));
        if let End::Jump(BlockId::ENTRY, args) = f.blocks[b].end
            && !tokens.is_empty()
        {
            let none = tokens.iter().map(|_| Atom::NoToken);
            let args: Vec<Atom> = f.atoms(args).iter().copied().chain(none).collect();
            f.blocks[b].end = End::Jump(BlockId::ENTRY, Range::push(&mut f.atoms, args));
        }
    }
    // Control comes to a block after all of the one it is declared in, a token bound late in that
    // among it.
    for block in f.blocks.iter_mut() {
        if let Some((p, k)) = &mut block.scope {
            *k = ranges[p.index()].len;
        }
    }
    for (block, range) in f.blocks.iter_mut().zip(ranges) {
        block.stmts = range;
    }
    f.stmts = stmts;
    let params = f.params(BlockId::ENTRY).iter().copied().chain(tokens.iter().map(|&(_, t)| t));
    let params: Vec<VarId> = params.collect();
    f.blocks[BlockId::ENTRY].params = Range::push(&mut f.params, params);
    f.tokens = tokens.len() as u32;
}
