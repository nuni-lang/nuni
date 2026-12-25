//! Tail recursion modulo `::`, before Perceus counts: a function that puts elements before the
//! list its own call gives, as `map` and `filter` do, builds that list from its front in a loop.
//! [`crate::trmc()`] does this for the other constructors, with addresses; a list needs none.
//!
//! A *site* is a block ending `r = f(args); c1 = a :: r; …; ck = b :: ck-1; return ck`. A function
//! with one under at least one `::` becomes two:
//! - a **worker** taking a list being built ([`Op::Add`]) after the function's parameters. A site
//!   adds its elements, the outermost first, and jumps to the entry: a loop where the function
//!   recursed. A self tail call passes the list on. Every value the function would return
//!   instead ends the list ([`Op::Built`]), and that is returned; what it puts before that value,
//!   as `[x]` puts `x` before `[]`, is added first, so that it is no block of its own.
//! - a **wrapper** under the function's own ID, so every other call and closure of it stays as it
//!   is, which runs the worker on `[]`.

use elmx_base::{Idx, IndexVec, NO_NAME, Range};
use elmx_core::{Layout, LayoutId, NIL};
use elmx_low::{Atom, Block, BlockId, Cell, End, Func, FuncId, Low, Op, Stmt, Var, VarId};

/// Turns every function with a site under a `::` into a worker and a wrapper. Debug builds check
/// the result (B-I3).
pub fn builders(low: &mut Low) {
    let list = [low.layouts.intern(Layout::Ptr), low.layouts.intern(Layout::Int)];
    for id in 0..low.funcs.len() {
        let id = FuncId::from_usize(id);
        let f = &low.funcs[id];
        if f.ret != list {
            continue;
        }
        let sites: Vec<Option<Site>> = (0..f.blocks.len()).map(|b| site(f, id, BlockId::from_usize(b))).collect();
        if !sites.iter().flatten().any(|s| s.call.is_some() && !s.added.is_empty()) {
            continue;
        }
        let worker = low.funcs.next_index();
        let made = worker_of(f, &sites, list);
        low.funcs[id] = wrapper(f, worker, list);
        low.funcs.push(made);
    }
    #[cfg(debug_assertions)]
    if let Err(e) = elmx_low::check(low) {
        panic!("building lists broke B-I3: {:?}", &e[..e.len().min(3)]);
    }
}

/// A block's end that puts elements before a list, or gives its function's own value.
struct Site {
    /// How many of the block's statements come before it.
    start: usize,
    /// The arguments of the function's own call, whose value the list is, if it is one: a worker
    /// loops there.
    call: Option<Range<Atom>>,
    /// The list otherwise: its block and position.
    list: Vec<Atom>,
    /// What goes before the list, the outermost first.
    added: Vec<(Cell, Vec<Atom>)>,
}

/// The site block `b` of function `id` ends in, if any: walking back from the list returned, each
/// two statements bind a list and its position, and it is elements before the list the two before
/// bind, until the call or a list made otherwise. Nothing else may use those, which holds if no
/// block is declared after them and no element is one of them.
fn site(f: &Func, id: FuncId, b: BlockId) -> Option<Site> {
    let End::Return(returned) = f.blocks[b].end else { return None };
    let stmts = f.stmts(b);
    let mut want = f.atoms(returned).to_vec();
    let mut added = Vec::new();
    let mut bound = Vec::new();
    let mut start = stmts.len();
    let mut call = None;
    while let Some(i) = start.checked_sub(2)
        && let [Stmt::Let { var, op }, Stmt::Let { var: at, op: Op::Result(of, 1) }] = stmts[i..start]
        && of == var
        && want == [Atom::Var(var), Atom::Var(at)]
        && call.is_none()
    {
        match op {
            Op::Cons(cell, args) => {
                let (words, rest) = f.atoms(args).split_at(args.len as usize - 2);
                want = rest.to_vec();
                added.push((cell, words.to_vec()));
            }
            Op::Call(g, args) if g == id => call = Some(args),
            _ => break,
        }
        bound.extend([Atom::Var(var), Atom::Var(at)]);
        start = i;
    }
    let declared =
        |block: &Block| matches!(block.scope, Some((p, k)) if p == b && k as usize > start);
    let uses = added.iter().flat_map(|(_, words)| words).any(|a| bound.contains(a));
    let alone = !bound.is_empty() && !uses && !f.blocks.iter().any(declared);
    alone.then_some(Site { start, call, list: want, added })
}

/// The worker of `f`, `sites` being its blocks': `f`'s code with a list being built after its
/// parameters.
fn worker_of(f: &Func, sites: &[Option<Site>], [ptr, int]: [LayoutId; 2]) -> Func {
    let mut w = f.clone();
    w.captured = 0;
    w.stmts = Vec::with_capacity(f.stmts.len());
    let to = w.vars.push(Var { name: NO_NAME, layout: ptr });
    let entry = f.params(BlockId::ENTRY).iter().copied().chain([to]);
    w.blocks[BlockId::ENTRY].params = Range::push(&mut w.params, entry);
    for ((b, block), site) in f.blocks.iter_enumerated().zip(sites) {
        let start = w.stmts.len();
        let old = f.stmts(b);
        let end = match (site, block.end) {
            (Some(site), _) => {
                w.stmts.extend_from_slice(&old[..site.start]);
                let mut list = Atom::Var(to);
                for (cell, words) in &site.added {
                    let args = [list].into_iter().chain(words.iter().copied());
                    let args = Range::push(&mut w.atoms, args);
                    list = w.bind(Op::Add(*cell, args), ptr);
                }
                match site.call {
                    Some(args) => next(&mut w, args, list),
                    None => built(&mut w, list, &site.list, [ptr, int]),
                }
            }
            (None, End::Return(rest)) => {
                w.stmts.extend_from_slice(old);
                built(&mut w, Atom::Var(to), f.atoms(rest), [ptr, int])
            }
            (None, End::Jump(BlockId::ENTRY, args)) => {
                w.stmts.extend_from_slice(old);
                next(&mut w, args, Atom::Var(to))
            }
            (None, end) => {
                w.stmts.extend_from_slice(old);
                end
            }
        };
        w.blocks[b].stmts = Range::since(start, &w.stmts);
        w.blocks[b].end = end;
    }
    w
}

/// The end of worker `w`: `list`, built, goes on with the list `rest`, and is returned.
fn built(w: &mut Func, list: Atom, rest: &[Atom], [ptr, int]: [LayoutId; 2]) -> End {
    let args = Range::push(&mut w.atoms, [list].iter().chain(rest).copied());
    let block = VarId::from_usize(w.vars.len());
    let results = [w.bind(Op::Built(args), ptr), w.bind(Op::Result(block, 1), int)];
    End::Return(Range::push(&mut w.atoms, results))
}

/// Another turn of worker `w` with `args` and `list`.
fn next(w: &mut Func, args: Range<Atom>, list: Atom) -> End {
    let args: Vec<Atom> = w.atoms(args).iter().copied().chain([list]).collect();
    End::Jump(BlockId::ENTRY, Range::push(&mut w.atoms, args))
}

/// The wrapper of `f`, whose worker is `worker`: the worker run on `[]`.
fn wrapper(f: &Func, worker: FuncId, [ptr, int]: [LayoutId; 2]) -> Func {
    let mut vars = IndexVec::new();
    let params: Vec<VarId> =
        f.params(BlockId::ENTRY).iter().map(|&p| vars.push(f.vars[p])).collect();
    let mut w = Func {
        site: f.site,
        captured: f.captured,
        borrowed: Vec::new(),
        tokens: 0,
        ret: f.ret.clone(),
        atoms: params.iter().map(|&p| Atom::Var(p)).chain([Atom::Imm(NIL)]).collect(),
        vars,
        blocks: IndexVec::new(),
        stmts: Vec::new(),
        params,
        arms: Vec::new(),
    };
    let args = Range::since(0, &w.atoms);
    let block = VarId::from_usize(w.vars.len());
    let results = [w.bind(Op::Call(worker, args), ptr), w.bind(Op::Result(block, 1), int)];
    let end = End::Return(Range::push(&mut w.atoms, results));
    let (params, stmts) = (Range::since(0, &w.params), Range::since(0, &w.stmts));
    w.blocks.push(Block { params, stmts, end, scope: None });
    w
}
