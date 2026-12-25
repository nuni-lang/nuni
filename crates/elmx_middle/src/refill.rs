//! Lists built in the block of the list they are built from, over counted Low.
//!
//! A worker of [`crate::builders()`] that walks a list it owns, and in each turn adds at most one
//! element like those it walks after going past one, as `map` and `filter` over a list do, never has
//! more elements built than it has gone past. So if no one else holds the list, and it is one
//! block, what is built fits in the elements already read, and the block is written in place:
//! nothing is allocated and nothing copied.
//!
//! Such a worker gets a copy that does this. In the copy the block stays one variable, owned, through
//! the loop: the list's end is where its position meets the block's ([`Op::More`]), an element's
//! pointers are moved out ([`Op::Out`]), and the list being built is the count of elements written,
//! the position the next goes to ([`Op::Put`]). The end of the list cuts the block there
//! ([`Op::Cut`]). A third function, called in place of the worker where a list starts to be built,
//! chooses between the two ([`Op::Lend`]).

use elmx_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use elmx_base::{Idx, IndexVec, NO_NAME, Range};
use elmx_core::{Layout, LayoutId, NIL, Prim};
use elmx_low::{Atom, Block, BlockId, Cell, End, Func, FuncId, Low, Op, Stmt, Var, VarId};

/// Gives each worker that can build in the block it walks a copy that does. Debug builds check the
/// result (B-I3, B-I6).
pub fn refill(low: &mut Low) {
    let int = low.layouts.intern(Layout::Int);
    let mut chosen: HashMap<FuncId, FuncId> = HashMap::default();
    for g in 0..low.funcs.len() {
        let g = FuncId::from_usize(g);
        let Some(walk) = Walk::of(low, &low.funcs[g]) else { continue };
        let copy = walk.copy(&low.funcs[g], int);
        let chooser = walk.chooser(&low.funcs[g], (g, low.funcs.next_index()), int);
        low.funcs.push(copy);
        chosen.insert(g, low.funcs.push(chooser));
    }
    let choosers: HashSet<FuncId> = chosen.values().copied().collect();
    for g in 0..low.funcs.len() {
        let g = FuncId::from_usize(g);
        if choosers.contains(&g) {
            continue;
        }
        for i in 0..low.funcs[g].stmts.len() {
            let Stmt::Let { var, op: Op::Call(to, args) } = low.funcs[g].stmts[i] else { continue };
            let Some(&chooser) = chosen.get(&to) else { continue };
            let list = list(&low.funcs[to]).expect("a worker");
            let mut args = low.funcs[g].atoms(args).to_vec();
            if args.remove(list) != Atom::Imm(NIL) {
                continue;
            }
            let f = &mut low.funcs[g];
            let args = Range::push(&mut f.atoms, args);
            f.stmts[i] = Stmt::Let { var, op: Op::Call(chooser, args) };
        }
    }
    #[cfg(debug_assertions)]
    if let Err(e) = elmx_low::check_ownership(low) {
        panic!("building in place broke B-I3 or B-I6: {:?}", &e[..e.len().min(3)]);
    }
}

/// The parameter of `f` that is a list being built, if `f` is a worker of [`crate::builders()`].
fn list(f: &Func) -> Option<usize> {
    let first = |s: &Stmt| match *s {
        Stmt::Let { op: Op::Built(args), .. } => Some(f.atoms(args)[0]),
        _ => None,
    };
    let to = f.stmts.iter().find_map(first)?;
    f.params(BlockId::ENTRY).iter().position(|&p| Atom::Var(p) == to)
}

/// How a worker walks the list it can build in.
struct Walk {
    /// The entry's parameter that is the list's block, the next being its position, and the one that
    /// is the list being built.
    from: usize,
    list: usize,
    block: VarId,
    at: VarId,
    to: VarId,
    /// The variables read as what follows the first element.
    next: HashSet<VarId>,
    cell: Cell,
}

impl Walk {
    /// How worker `f` does, if it does.
    fn of(low: &Low, f: &Func) -> Option<Walk> {
        let list = list(f)?;
        let params = f.params(BlockId::ENTRY);
        let passed = f.stmts.iter().find_map(|s| match *s {
            Stmt::Pass { block, at: Atom::Var(at), cell, .. } => Some((block, at, cell)),
            _ => None,
        });
        let (block, at, cell) = passed?;
        let from = params.iter().position(|&p| p == block)?;
        if params.get(from + 1) != Some(&at) || f.borrows(from) || low.layouts[f.vars[at].layout] != Layout::Int {
            return None;
        }
        let next = f.stmts.iter().filter_map(|s| match *s {
            Stmt::Let { var, op: Op::Next(_, Atom::Var(of), _) } if of == block => Some(var),
            _ => None,
        });
        let walk = Walk { from, list, block, at, to: params[list], next: next.collect(), cell };
        walk.holds(f).then_some(walk)
    }

    /// Whether nothing in `f` uses the list but to read its first element, go past it and take
    /// another turn, nor the list being built but to add an element after going past one, take
    /// another turn, or end; and every turn's end but another turn is at the walked list's.
    fn holds(&self, f: &Func) -> bool {
        let (block, at, to) = (Atom::Var(self.block), Atom::Var(self.at), Atom::Var(self.to));
        let after = |a: Atom| {
            f.stmts.iter().any(|&s| matches!(s, Stmt::Let { var, op: Op::After(of, i) } if (a, of, i) == (Atom::Var(var), block, at)))
        };
        let next = |a: &Atom| matches!(a, Atom::Var(v) if self.next.contains(v));
        let adds = f.stmts.iter().filter_map(|&s| match s {
            Stmt::Let { var, op: Op::Add(_, args) } if f.atoms(args)[0] == to => Some(Atom::Var(var)),
            _ => None,
        });
        let added: Vec<Atom> = adds.collect();
        // Whether an atom is one only the uses below may have.
        let kept = |a: &Atom| *a == block || *a == to || next(a) || added.contains(a);
        let plain = |atoms: &[Atom]| !atoms.iter().any(kept);
        for (b, body) in f.blocks.iter_enumerated() {
            let empty = self.empty(f, b);
            for (i, &s) in f.stmts(b).iter().enumerate() {
                let ok = match s {
                    Stmt::Drop(v) if v == self.block => empty,
                    Stmt::Dup(v) | Stmt::Drop(v) | Stmt::Free(v) => plain(&[Atom::Var(v)]),
                    Stmt::Store { value, .. } => plain(&[value]),
                    Stmt::Pass { block: of, at: i, kept, .. } if of == self.block => {
                        let (last, words) = f.atoms(kept).split_last().expect("what follows");
                        i == at && next(last) && plain(words)
                    }
                    Stmt::Pass { block: of, kept, .. } => plain(&[Atom::Var(of)]) && plain(f.atoms(kept)),
                    Stmt::Let { op, .. } => match op {
                        Op::Tag(of, _) => of == block || next(&of) || !kept(&of),
                        Op::Item { block: of, at: i, .. } | Op::Next(_, of, i) | Op::After(of, i) => {
                            of == block && i == at || !kept(&of)
                        }
                        Op::Add(cell, args) if f.atoms(args)[0] == to => {
                            let words = &f.atoms(args)[1..];
                            cell == self.cell
                                && words.len() == cell.width as usize
                                && plain(words)
                                && self.passed(f, (b, i))
                        }
                        Op::Built(args) if f.atoms(args)[0] == to => empty && plain(&f.atoms(args)[1..]),
                        Op::Prim(_, args)
                        | Op::Call(_, args)
                        | Op::Closure(_, args)
                        | Op::Con(_, args)
                        | Op::Cons(_, args)
                        | Op::Add(_, args)
                        | Op::Built(args) => plain(f.atoms(args)),
                        Op::Reuse { fields, .. } => plain(f.atoms(fields)),
                        Op::Take(of, fields) => plain(&[Atom::Var(of)]) && plain(f.atoms(fields)),
                        Op::Apply(g, args) => plain(&[g]) && plain(f.atoms(args)),
                        Op::Field(of, _) | Op::Sole(of) | Op::Filled(of) => plain(&[of]),
                        Op::Slot(of, _) => plain(&[Atom::Var(of)]),
                        Op::Result(..) | Op::Root | Op::Global(_) | Op::Fail => true,
                        Op::Seek(of, ..) => plain(&[of]),
                        Op::Set(_, args) | Op::Push(_, args) | Op::Append(_, args) => plain(f.atoms(args)),
                        Op::Lend(..) | Op::More(..) | Op::Out { .. } | Op::Put(..) | Op::Cut(_) => false,
                    },
                };
                if !ok {
                    return false;
                }
            }
            let ok = match body.end {
                End::Jump(BlockId::ENTRY, args) => {
                    let args = f.atoms(args);
                    let (list, i) = (args[self.from], args[self.from + 1]);
                    let goes = list == block && i == at || next(&list) && after(i);
                    let builds = args[self.list] == to || added.contains(&args[self.list]);
                    let mut others = (0..args.len()).filter(|&k| k != self.from && k != self.list);
                    goes && builds && others.all(|k| !kept(&args[k]))
                }
                End::Jump(_, args) => plain(f.atoms(args)),
                End::Return(args) => empty && plain(f.atoms(args)),
                End::Switch { .. } => true,
            };
            if !ok {
                return false;
            }
        }
        true
    }

    /// Whether the walked list is `[]` in block `b` of `f`: whether it is inside that arm of a
    /// switch on the list's tag.
    fn empty(&self, f: &Func, mut b: BlockId) -> bool {
        while let Some((p, _)) = f.blocks[b].scope {
            if let End::Switch { on: Atom::Var(on), arms, .. } = f.blocks[p].end
                && f.arms(arms).contains(&(i64::from(NIL), b))
                && f.stmts.iter().any(|&s| {
                    matches!(s, Stmt::Let { var, op: Op::Tag(Atom::Var(of), _) } if var == on && of == self.block)
                })
            {
                return true;
            }
            b = p;
        }
        false
    }

    /// Whether every way to statement `at` of `f` went past an element: a pass before it in its
    /// block, or in one it is inside of.
    fn passed(&self, f: &Func, (mut b, mut i): (BlockId, usize)) -> bool {
        loop {
            let pass = |s: &Stmt| matches!(s, Stmt::Pass { block, .. } if *block == self.block);
            if f.stmts(b)[..i].iter().any(pass) {
                return true;
            }
            let Some((p, k)) = f.blocks[b].scope else { return false };
            (b, i) = (p, k as usize);
        }
    }

    /// The copy of worker `f` that builds in the block it walks: the list being built is the
    /// position its next element goes to.
    fn copy(&self, f: &Func, int: LayoutId) -> Func {
        let (block, at, to) = (Atom::Var(self.block), Atom::Var(self.at), Atom::Var(self.to));
        let mut w = f.clone();
        w.vars[self.to].layout = int;
        // What is kept of each element is moved out where it is read.
        let mut out: HashSet<VarId> = HashSet::default();
        for &s in &f.stmts {
            if let Stmt::Pass { block, kept, .. } = s
                && block == self.block
            {
                let words = &f.atoms(kept)[..self.cell.pointers as usize];
                out.extend(words.iter().filter_map(|a| if let Atom::Var(v) = a { Some(*v) } else { None }));
            }
        }
        w.stmts = Vec::with_capacity(f.stmts.len());
        let mut places: Vec<Vec<u32>> = Vec::with_capacity(f.blocks.len());
        for (b, body) in f.blocks.iter_enumerated() {
            let start = w.stmts.len();
            let mut place = Vec::new();
            for &s in f.stmts(b) {
                place.push((w.stmts.len() - start) as u32);
                let op = match s {
                    Stmt::Drop(v) if v == self.block => continue,
                    Stmt::Pass { block: of, kept, .. } if of == self.block => {
                        for slot in 0..self.cell.pointers {
                            if f.atoms(kept)[slot as usize] == Atom::Hole {
                                let ptr = f.vars[self.block].layout;
                                let Atom::Var(x) = w.bind(Op::Out { block, at, slot, cell: self.cell }, ptr)
                                else {
                                    unreachable!("a variable")
                                };
                                w.stmts.push(Stmt::Drop(x));
                            }
                        }
                        continue;
                    }
                    Stmt::Let { var, op } => match op {
                        Op::Tag(of, _) if of == block => (var, Op::More(block, at)),
                        // Whether anything follows is whether the next position is the block's end.
                        Op::Tag(Atom::Var(of), _) if self.next.contains(&of) => {
                            let one = Range::push(&mut w.atoms, [at, Atom::Int(1)]);
                            let after = w.bind(Op::Prim(Prim::Add, one), int);
                            (var, Op::More(block, after))
                        }
                        Op::Next(_, of, _) if of == block => continue,
                        Op::After(of, _) if of == block => {
                            (var, Op::Prim(Prim::Add, Range::push(&mut w.atoms, [at, Atom::Int(1)])))
                        }
                        Op::Item { slot, cell, .. } if out.contains(&var) => {
                            (var, Op::Out { block, at, slot, cell })
                        }
                        Op::Add(cell, args) if f.atoms(args)[0] == to => {
                            w.vars[var].layout = int;
                            let words = f.atoms(args)[1..].iter().copied();
                            (var, Op::Put(cell, Range::push(&mut w.atoms, [block, to].into_iter().chain(words))))
                        }
                        Op::Built(args) if f.atoms(args)[0] == to => {
                            let rest = f.atoms(args)[1..].iter().copied();
                            (var, Op::Cut(Range::push(&mut w.atoms, [block, to].into_iter().chain(rest))))
                        }
                        op => (var, op),
                    },
                    s => {
                        w.stmts.push(s);
                        continue;
                    }
                };
                w.stmts.push(Stmt::Let { var: op.0, op: op.1 });
            }
            place.push((w.stmts.len() - start) as u32);
            places.push(place);
            w.blocks[b].stmts = Range::since(start, &w.stmts);
            if let End::Jump(BlockId::ENTRY, args) = body.end {
                let mut args = f.atoms(args).to_vec();
                args[self.from] = block;
                w.blocks[b].end = End::Jump(BlockId::ENTRY, Range::push(&mut w.atoms, args));
            }
        }
        for block in w.blocks.iter_mut() {
            if let Some((p, k)) = &mut block.scope {
                *k = places[p.index()][*k as usize];
            }
        }
        w
    }

    /// The function a list starts to be built by: of worker `f`'s parameters but the list being
    /// built, it calls `g`, which is `f`, on `[]`, or `copy` if the walked list can be built in.
    fn chooser(&self, f: &Func, (g, copy): (FuncId, FuncId), int: LayoutId) -> Func {
        let mut vars = IndexVec::new();
        let mut args: Vec<Atom> =
            f.params(BlockId::ENTRY).iter().map(|&p| Atom::Var(vars.push(f.vars[p]))).collect();
        let Atom::Var(list) = args[self.list] else { unreachable!("a variable") };
        let params: Vec<VarId> =
            vars.iter_enumerated().map(|(v, _)| v).filter(|&v| v != list).collect();
        // The variable of the list being built is the test's here.
        vars[list] = Var { name: NO_NAME, layout: int };
        let mut borrowed = f.borrowed.clone();
        if self.list < borrowed.len() {
            borrowed.remove(self.list);
        }
        let mut c = Func {
            site: f.site,
            captured: 0,
            borrowed,
            tokens: f.tokens,
            ret: f.ret.clone(),
            vars,
            blocks: IndexVec::new(),
            stmts: vec![Stmt::Let { var: list, op: Op::Lend(args[self.from], args[self.from + 1]) }],
            atoms: Vec::new(),
            arms: vec![(1, BlockId::from_usize(1)), (0, BlockId::from_usize(2))],
            params,
        };
        let on = End::Switch { on: Atom::Var(list), arms: Range::since(0, &c.arms), default: None };
        let (params, stmts) = (Range::since(0, &c.params), Range::since(0, &c.stmts));
        c.blocks.push(Block { params, stmts, end: on, scope: None });
        for (to, start) in [(copy, args[self.from + 1]), (g, Atom::Imm(NIL))] {
            args[self.list] = start;
            let first = c.stmts.len();
            let args = Range::push(&mut c.atoms, args.iter().copied());
            let block = VarId::from_usize(c.vars.len());
            let results = [c.bind(Op::Call(to, args), f.ret[0]), c.bind(Op::Result(block, 1), f.ret[1])];
            let end = End::Return(Range::push(&mut c.atoms, results));
            let stmts = Range::since(first, &c.stmts);
            c.blocks.push(Block { params: Range::default(), stmts, end, scope: Some((BlockId::ENTRY, 1)) });
        }
        c
    }
}
