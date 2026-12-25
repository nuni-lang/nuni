//! Tail recursion modulo cons (`language.md`, *Low IR and Perceus*; Leijen and Lorenzen, "Tail
//! Recursion Modulo Context", POPL 2023), for constructor contexts, before Perceus counts.
//!
//! A call of a function to itself is a *site* when its value goes into a constructor alone,
//! that one's into another alone, and so on, and the last is returned: a block ending
//! `r = f(args); c1 = Con(…r…); …; ck = Con(…ck-1…); return ck`. A function with a site
//! under at least one constructor becomes two:
//! - a **worker** taking a destination after the function's parameters: the address of a hole.
//!   Every value the function would return is stored there instead. A site makes its
//!   constructors in their order, the innermost with a hole where the call's value goes, stores
//!   the outermost into the destination and jumps to the entry, its destination the hole: a loop
//!   where the function recursed. A self tail call keeps its destination.
//! - a **wrapper** under the function's own ID, so every other call and closure of it stays as
//!   it is: it makes a place outside the heap, runs the worker into it, and returns what fills
//!   it.
//!
//! Evaluation keeps its order but for where a site's constructors are made: before the call
//! rather than after, which only the point of running out of memory can tell.
//!
//! An address is not counted: what it is in is alive, being held, through the holes filled so
//! far, by the wrapper's place, and nothing else can hold it before the worker is done.

use nuni_base::{Idx, IndexVec, NO_NAME, Range};
use nuni_core::{Layout, LayoutId};
use nuni_low::{Atom, Block, BlockId, End, Func, FuncId, Low, Op, Stmt, Var, VarId};

/// Turns every function with a site under a constructor into a worker and a wrapper. Debug
/// builds check the result (B-I3).
pub fn trmc(low: &mut Low) {
    let layouts = (low.layouts.intern(Layout::Slot), low.layouts.intern(Layout::Int));
    for id in 0..low.funcs.len() {
        let id = FuncId::from_usize(id);
        let f = &low.funcs[id];
        let sites = sites(f, id);
        if sites.iter().any(|&(b, call)| call + 1 < f.stmts(b).len()) {
            let worker = low.funcs.next_index();
            let worker_func = worker_of(f, &sites, layouts);
            low.funcs[id] = wrapper(f, worker, layouts);
            low.funcs.push(worker_func);
        }
    }
    #[cfg(debug_assertions)]
    if let Err(e) = nuni_low::check(low) {
        panic!("TRMC broke B-I3: {:?}", &e[..e.len().min(3)]);
    }
}

/// The sites of function `id`: each block ending in one, and the index of its call among the
/// block's statements. A block declared after the call could see the chain's variables, so
/// none may be.
fn sites(f: &Func, id: FuncId) -> Vec<(BlockId, usize)> {
    let mut declared = vec![0; f.blocks.len()];
    for block in f.blocks.iter() {
        if let Some((p, k)) = block.scope {
            declared[p.index()] = declared[p.index()].max(k as usize);
        }
    }
    let site = |b: BlockId| site(f, id, b).filter(|&call| declared[b.index()] <= call);
    f.blocks.iter_enumerated().filter_map(|(b, _)| Some((b, site(b)?))).collect()
}

/// The index of the call of block `b`'s site, if it ends in one: walking back from the
/// returned variable, each statement binds a constructor holding the variable the statement
/// before binds, until the call; and each variable of the chain is used once, by the next or
/// the return, and nowhere else.
fn site(f: &Func, id: FuncId, b: BlockId) -> Option<usize> {
    let returned = f.returned(b)?;
    let Atom::Var(mut want) = returned else { return None };
    let stmts = f.stmts(b);
    let mut i = stmts.len();
    let call = loop {
        i = i.checked_sub(1)?;
        let (var, op) = let_of(stmts[i])?;
        if var != want {
            return None;
        }
        match op {
            Op::Call(g, _) if g == id => break i,
            Op::Con(_, fields) => {
                want = let_of(stmts[i.checked_sub(1)?])?.0;
                if !f.atoms(fields).contains(&Atom::Var(want)) {
                    return None;
                }
            }
            _ => return None,
        }
    };
    let chain: Vec<VarId> = stmts[call..].iter().filter_map(|&s| Some(let_of(s)?.0)).collect();
    let mut uses = vec![0u32; chain.len()];
    let fields = stmts[call + 1..].iter().flat_map(|&s| f.atoms(fields_of(s)));
    for &a in fields.chain([&returned]) {
        if let Some(k) = chain.iter().position(|&c| a == Atom::Var(c)) {
            uses[k] += 1;
        }
    }
    uses.iter().all(|&n| n == 1).then_some(call)
}

/// The variable and operation of a `let`.
fn let_of(s: Stmt) -> Option<(VarId, Op)> {
    match s {
        Stmt::Let { var, op } => Some((var, op)),
        _ => None,
    }
}

/// The fields of a chain's constructor.
fn fields_of(s: Stmt) -> Range<Atom> {
    match s {
        Stmt::Let { op: Op::Con(_, fields), .. } => fields,
        _ => unreachable!("a site's chain is of constructors"),
    }
}

/// The worker of `f`, whose sites are `sites`: `f`'s code with a destination after its
/// parameters. `layouts` are an address's and an integer's.
fn worker_of(f: &Func, sites: &[(BlockId, usize)], (address, int): (LayoutId, LayoutId)) -> Func {
    let mut w = f.clone();
    w.captured = 0;
    w.ret = vec![int];
    let dest = w.vars.push(Var { name: NO_NAME, layout: address });
    let entry = f.params(BlockId::ENTRY).iter().copied().chain([dest]);
    w.blocks[BlockId::ENTRY].params = Range::push(&mut w.params, entry);
    let mut stmts = Vec::with_capacity(f.stmts.len());
    for (b, block) in f.blocks.iter_enumerated() {
        let start = stmts.len();
        let old = f.stmts(b);
        let end = match (sites.iter().find(|s| s.0 == b), block.end) {
            (Some(&(_, call)), _) => {
                stmts.extend_from_slice(&old[..call]);
                let Some((_, Op::Call(_, args))) = let_of(old[call]) else {
                    unreachable!("a site starts with its call")
                };
                let hole = w.vars.push(Var { name: NO_NAME, layout: address });
                let next = match build(&mut w, &mut stmts, &old[call..], hole) {
                    Some(last) => {
                        stmts.push(Stmt::Store { slot: dest, value: Atom::Var(last) });
                        hole
                    }
                    None => dest,
                };
                let args: Vec<Atom> = w.atoms(args).iter().copied().chain([Atom::Var(next)]).collect();
                End::Jump(BlockId::ENTRY, Range::push(&mut w.atoms, args))
            }
            (None, End::Return(_)) => {
                stmts.extend_from_slice(old);
                let value = f.returned(b).expect("a function with a site has one result");
                stmts.push(Stmt::Store { slot: dest, value });
                End::Return(Range::push(&mut w.atoms, [Atom::Int(0)]))
            }
            (None, End::Jump(BlockId::ENTRY, args)) => {
                stmts.extend_from_slice(old);
                let args: Vec<Atom> = w.atoms(args).iter().copied().chain([Atom::Var(dest)]).collect();
                End::Jump(BlockId::ENTRY, Range::push(&mut w.atoms, args))
            }
            (None, end) => {
                stmts.extend_from_slice(old);
                end
            }
        };
        w.blocks[b].stmts = Range::since(start, &stmts);
        w.blocks[b].end = end;
    }
    w.stmts = stmts;
    w
}

/// A site's constructors, `site` (its call, then its chain), made into `stmts`, the innermost
/// with a hole for the call's value, whose address `hole` becomes; the outermost, or none if the
/// site is a self tail call.
fn build(w: &mut Func, stmts: &mut Vec<Stmt>, site: &[Stmt], hole: VarId) -> Option<VarId> {
    let (value, _) = let_of(site[0]).expect("a call");
    let (&inner, outer) = site[1..].split_first()?;
    let Some((cell, Op::Con(tag, fields))) = let_of(inner) else { unreachable!("a chain") };
    let mut fields = w.atoms(fields).to_vec();
    let slot = fields.iter().position(|&a| a == Atom::Var(value)).expect("the call's value");
    fields[slot] = Atom::Hole;
    let fields = Range::push(&mut w.atoms, fields);
    stmts.push(Stmt::Let { var: cell, op: Op::Con(tag, fields) });
    stmts.push(Stmt::Let { var: hole, op: Op::Slot(cell, slot as u32) });
    stmts.extend_from_slice(outer);
    Some(let_of(*site.last().expect("a chain")).expect("a constructor").0)
}

/// The wrapper of `f`, whose worker is `worker`: a place, the worker run into it, and what fills
/// it returned.
fn wrapper(f: &Func, worker: FuncId, (address, int): (LayoutId, LayoutId)) -> Func {
    let mut vars = IndexVec::new();
    let params: Vec<VarId> =
        f.params(BlockId::ENTRY).iter().map(|&p| vars.push(f.vars[p])).collect();
    let root = vars.push(Var { name: NO_NAME, layout: address });
    let done = vars.push(Var { name: NO_NAME, layout: int });
    let value = vars.push(Var { name: NO_NAME, layout: f.ret[0] });
    let mut atoms: Vec<Atom> = params.iter().chain([&root]).map(|&p| Atom::Var(p)).collect();
    let args = Range::since(0, &atoms);
    let returned = Range::push(&mut atoms, [Atom::Var(value)]);
    let stmts = vec![
        Stmt::Let { var: root, op: Op::Root },
        Stmt::Let { var: done, op: Op::Call(worker, args) },
        Stmt::Let { var: value, op: Op::Filled(Atom::Var(root)) },
    ];
    let entry = Block {
        params: Range::since(0, &params),
        stmts: Range::since(0, &stmts),
        end: End::Return(returned),
        scope: None,
    };
    Func {
        site: f.site,
        captured: f.captured,
        borrowed: Vec::new(),
        tokens: 0,
        ret: f.ret.clone(),
        vars,
        blocks: [entry].into_iter().collect(),
        stmts,
        atoms,
        params,
        arms: Vec::new(),
    }
}
