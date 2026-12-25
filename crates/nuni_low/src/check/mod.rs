//! The Low checker (B-I3, `language.md` Part IV): every operand an atom bound in scope, a hole
//! only a constructor's field, layouts agreeing at every use, every jump in scope, every object
//! within its header's widths.
//!
//! Scope follows the blocks' declarations: a block sees its parameters, its statements so
//! far, and what the block it is declared in saw after the prefix it was declared at. Each
//! function's blocks are walked in that tree, depth first from an explicit stack, marking the
//! variables in scope and unmarking them on the way out, so checking is linear however deep
//! blocks nest. A jump goes to the entry (a self tail call) or to a block declared in a block
//! it is inside, but not one it is inside; control loops only through the entry. The end of
//! a block is in tail position by construction.

mod ownership;

pub use ownership::check_ownership;

use nuni_base::Idx;
use nuni_core::{Layout, NIL};
use nuni_core::layout::{MAX_CTORS, MAX_POINTERS};

use crate::ir::{pointers, Atom, BlockId, Cell, ConstKind, End, Func, FuncId, Low, Op, Stmt, Top, VarId};

/// A rule a Low program breaks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LowError {
    /// The function and block, if the rule is a function's (not a global's, a root's or a
    /// constant's).
    pub at: Option<(FuncId, BlockId)>,
    /// The rule it breaks.
    pub message: String,
}

/// Checks `low` (B-I3).
pub fn check(low: &Low) -> Result<(), Vec<LowError>> {
    let mut errors = Vec::new();
    let mut program = |message: String| errors.push(LowError { at: None, message });
    for (k, c) in low.consts.iter_enumerated() {
        let earlier = c.fields.iter().all(|a| match *a {
            Atom::Var(_) | Atom::Hole | Atom::NoToken => false,
            Atom::Const(j) => j < k,
            Atom::Int(_) | Atom::Float(_) | Atom::Imm(_) | Atom::Str(_) => true,
        });
        if !earlier {
            program(format!("{k:?} holds a variable, a hole or a constant not before it"));
            continue;
        }
        let row = match c.kind {
            ConstKind::Con(tag) => {
                if tag as usize >= MAX_CTORS || c.fields.is_empty() {
                    program(format!("{k:?} is past the header's tag, or has no fields"));
                }
                c.fields.len()
            }
            ConstKind::List(cell, next) => {
                let width = cell.width.max(1) as usize;
                let ends = match next {
                    Atom::Const(j) => j < k && matches!(low.consts[j].kind, ConstKind::List(..)),
                    next => next == Atom::Imm(NIL),
                };
                if !ends || c.fields.is_empty() || c.fields.len() % width != 0 {
                    program(format!("{k:?} is no list"));
                }
                let held = |row: &[Atom]| pointers(row.iter().map(|a| a.layout(|_| Layout::Ptr)));
                if c.fields.chunks(width).any(|row| held(row) != cell.pointers as usize) {
                    program(format!("{k:?} holds elements not of its list's kind"));
                }
                width
            }
        };
        let layouts: Vec<Layout> = c
            .fields
            .iter()
            .map(|&a| a.layout(|_| unreachable!("no variable, checked above")))
            .collect();
        if let Some(message) = layouts.chunks(row.max(1)).find_map(|row| slots(row, "a constant's fields")) {
            program(message);
        }
    }
    for g in low.globals.iter() {
        let init = low.funcs.get(g.init);
        if !init.is_some_and(|f| f.arity() == 0 && f.captured == 0 && f.ret == [g.layout]) {
            program("a global's function takes parameters or returns another layout".into());
        }
    }
    for root in &low.roots {
        let ok = match *root {
            Top::Func(f) => low.funcs.get(f).is_some(),
            Top::Global(g) => low.globals.get(g).is_some(),
        };
        if !ok {
            program(format!("a root that is not in the program: {root:?}"));
        }
    }
    for (id, f) in low.funcs.iter_enumerated() {
        Checker { low, id, f, errors: &mut errors }.func();
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// What is wrong with an object's slots, if anything: they must be pointer-like first, at
/// most as many as the header counts.
fn slots(layouts: &[Layout], what: &str) -> Option<String> {
    let pointers = layouts.iter().take_while(|&&l| l == Layout::Ptr).count();
    if layouts[pointers..].contains(&Layout::Ptr) {
        Some(format!("{what} are not pointer-like first"))
    } else if pointers > MAX_POINTERS {
        Some(format!("{what} hold {pointers} pointers, past the header's count"))
    } else {
        None
    }
}

/// How a list's two values are held.
const LIST: [Layout; 2] = [Layout::Ptr, Layout::Int];

/// Checks one function.
struct Checker<'a> {
    low: &'a Low,
    id: FuncId,
    f: &'a Func,
    errors: &'a mut Vec<LowError>,
}

/// A block being walked: the next statement, the next block declared in it, and where its
/// bindings start on the undo stack.
struct Frame {
    block: BlockId,
    stmt: usize,
    child: usize,
    marks: usize,
}

/// How a block is entered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entered {
    Not,
    Switch,
    Jump,
}

/// What is in scope during the walk.
struct Scope {
    /// Variables bound so far anywhere, and those in scope now.
    bound: Vec<bool>,
    visible: Vec<bool>,
    /// Variables in scope, in binding order, to unmark on leaving their block.
    marks: Vec<VarId>,
    /// The blocks being walked, outermost first.
    open: Vec<bool>,
}

impl Checker<'_> {
    fn error(&mut self, block: BlockId, message: impl Into<String>) {
        let (at, message) = (Some((self.id, block)), message.into());
        self.errors.push(LowError { at, message });
    }

    fn func(&mut self) {
        let f = self.f;
        if !self.shape() {
            return;
        }
        if (f.captured + f.tokens) as usize > f.params(BlockId::ENTRY).len() {
            self.error(BlockId::ENTRY, "more captures and tokens than entry parameters");
        }
        let mut children: Vec<Vec<(u32, BlockId)>> = vec![Vec::new(); f.blocks.len()];
        for (b, block) in f.blocks.iter_enumerated() {
            match block.scope {
                None if b == BlockId::ENTRY => {}
                Some((p, k)) if p < b && k <= f.blocks[p].stmts.len => {
                    children[p.index()].push((k, b))
                }
                _ => self.error(b, "a block declared outside the tree of blocks"),
            }
        }
        for c in &mut children {
            c.sort_by_key(|&(k, _)| k);
        }
        let n = f.vars.len();
        let mut scope = Scope {
            bound: vec![false; n],
            visible: vec![false; n],
            marks: Vec::new(),
            open: vec![false; f.blocks.len()],
        };
        let mut stack = vec![self.enter(BlockId::ENTRY, &mut scope)];
        while let Some(top) = stack.last_mut() {
            let (b, stmt) = (top.block, top.stmt);
            if let Some(&(k, child)) = children[b.index()].get(top.child)
                && k as usize == stmt
            {
                top.child += 1;
                let frame = self.enter(child, &mut scope);
                stack.push(frame);
            } else if let Some(&s) = f.stmts(b).get(stmt) {
                top.stmt += 1;
                match s {
                    Stmt::Let { var, op } => {
                        self.op(b, op, var, &scope);
                        self.bind(b, var, &mut scope);
                    }
                    Stmt::Dup(v) | Stmt::Drop(v) | Stmt::Free(v) => {
                        if self.atom(b, Atom::Var(v), &scope) != Layout::Ptr {
                            self.error(b, format!("a count of {v:?}, a scalar"));
                        }
                    }
                    Stmt::Store { slot, value } => {
                        let want = [Layout::Slot, Layout::Ptr];
                        self.args(b, &[Atom::Var(slot), value], &want, "a store", &scope);
                    }
                    Stmt::Pass { block, at, cell, kept } => {
                        self.args(b, &[Atom::Var(block), at], &LIST, "a pass", &scope);
                        let kept = f.atoms(kept);
                        let mut ok = kept.len() == cell.pointers as usize + 1;
                        ok &= kept.last().is_some_and(|&next| next != Atom::Hole);
                        for &a in kept {
                            ok &= a == Atom::Hole || self.atom(b, a, &scope) == Layout::Ptr;
                        }
                        if !ok {
                            self.error(b, "a pass that keeps other than an element's pointers and what follows");
                        }
                    }
                }
            } else {
                let frame = stack.pop().expect("the top");
                self.end(b, &scope);
                for v in scope.marks.drain(frame.marks..) {
                    scope.visible[v.index()] = false;
                }
                scope.open[b.index()] = false;
            }
        }
        self.acyclic();
    }

    /// Checks that control loops only through the entry, and that a switch's arm is entered
    /// by its switch alone, so each arm starts where its switch left off.
    fn acyclic(&mut self) {
        let f = self.f;
        if f.forward().is_none() {
            self.error(BlockId::ENTRY, "a loop that does not pass through the entry");
        }
        let mut entered = vec![Entered::Not; f.blocks.len()];
        for (b, block) in f.blocks.iter_enumerated() {
            let by = if matches!(block.end, End::Switch { .. }) {
                Entered::Switch
            } else {
                Entered::Jump
            };
            for to in f.successors(b) {
                let e = &mut entered[to.index()];
                *e = match (*e, by) {
                    (Entered::Not, by) => by,
                    (Entered::Jump, Entered::Jump) => Entered::Jump,
                    _ => {
                        self.error(b, format!("{to:?}, a switch's arm, is entered otherwise too"));
                        Entered::Jump
                    }
                };
            }
        }
    }

    /// Whether every ID and run the function holds is within its arrays; the walk relies on
    /// it.
    fn shape(&mut self) -> bool {
        let f = self.f;
        let consts = self.low.consts.len();
        let var = |a: Atom| match a {
            Atom::Var(v) => v.index() < f.vars.len(),
            Atom::Const(k) => k.index() < consts,
            Atom::Int(_) | Atom::Float(_) | Atom::Imm(_) | Atom::Str(_) | Atom::Hole | Atom::NoToken => true,
        };
        let mut ok = !f.blocks.is_empty();
        for block in f.blocks.iter() {
            ok &= block.params.within(f.params.len()) && block.stmts.within(f.stmts.len());
            ok &= match block.end {
                End::Return(a) => a.within(f.atoms.len()),
                End::Jump(to, args) => to.index() < f.blocks.len() && args.within(f.atoms.len()),
                End::Switch { on, arms, default } => {
                    var(on)
                        && arms.within(f.arms.len())
                        && default.is_none_or(|d| d.index() < f.blocks.len())
                }
            };
            ok &= block.scope.is_none_or(|(p, _)| p.index() < f.blocks.len());
        }
        ok &= f.params.iter().all(|v| v.index() < f.vars.len());
        ok &= f.stmts.iter().all(|&s| match s {
            Stmt::Dup(v) | Stmt::Drop(v) | Stmt::Free(v) => v.index() < f.vars.len(),
            Stmt::Store { slot, value } => slot.index() < f.vars.len() && var(value),
            Stmt::Pass { block, at, kept, .. } => {
                block.index() < f.vars.len() && var(at) && kept.within(f.atoms.len())
            }
            Stmt::Let { var: v, op } => {
                v.index() < f.vars.len()
                    && match op {
                        Op::Prim(_, a) | Op::Con(_, a) | Op::Cons(_, a) | Op::Add(_, a) | Op::Built(a) | Op::Put(_, a) | Op::Cut(a) | Op::Set(_, a) | Op::Push(_, a) | Op::Append(_, a) => {
                            a.within(f.atoms.len())
                        }
                        Op::Seek(block, at, i) => var(block) && var(at) && var(i),
                        Op::Item { block, at, .. }
                        | Op::Out { block, at, .. }
                        | Op::Next(_, block, at)
                        | Op::After(block, at)
                        | Op::Lend(block, at)
                        | Op::More(block, at) => {
                            var(block) && var(at)
                        }
                        Op::Apply(g, a) => var(g) && a.within(f.atoms.len()),
                        Op::Call(g, a) | Op::Closure(g, a) => {
                            g.index() < self.low.funcs.len() && a.within(f.atoms.len())
                        }
                        Op::Global(g) => g.index() < self.low.globals.len(),
                        Op::Field(a, _) | Op::Tag(a, _) | Op::Sole(a) | Op::Filled(a) => var(a),
                        Op::Slot(v, _) | Op::Result(v, _) => v.index() < f.vars.len(),
                        Op::Root => true,
                        Op::Take(v, a) | Op::Reuse { token: v, fields: a, .. } => {
                            v.index() < f.vars.len() && a.within(f.atoms.len())
                        }
                        Op::Fail => true,
                    }
            }
        });
        ok &= f.atoms.iter().all(|&a| var(a));
        ok &= f.arms.iter().all(|&(_, b)| b.index() < f.blocks.len());
        let layouts = &self.low.layouts;
        ok &=
            !f.ret.is_empty() && f.ret.iter().all(|&l| layouts.get(l).is_some()) && f.vars.iter().all(|v| layouts.get(v.layout).is_some());
        if !ok {
            self.error(BlockId::ENTRY, "an ID or a run outside the function's arrays");
        }
        ok
    }

    /// Starts walking block `b`: its parameters come into scope.
    fn enter(&mut self, b: BlockId, scope: &mut Scope) -> Frame {
        scope.open[b.index()] = true;
        let frame = Frame { block: b, stmt: 0, child: 0, marks: scope.marks.len() };
        for &p in self.f.params(b) {
            self.bind(b, p, scope);
        }
        frame
    }

    fn bind(&mut self, b: BlockId, v: VarId, scope: &mut Scope) {
        if std::mem::replace(&mut scope.bound[v.index()], true) {
            self.error(b, format!("{v:?} is bound twice"));
        }
        scope.visible[v.index()] = true;
        scope.marks.push(v);
    }

    /// The layout of `a`, checking a variable is in scope and a hole is not there: a hole is
    /// only a constructor's field.
    fn atom(&mut self, b: BlockId, a: Atom, scope: &Scope) -> Layout {
        match a {
            Atom::Var(v) if !scope.visible[v.index()] => {
                self.error(b, format!("{v:?} is used out of its scope"))
            }
            Atom::Hole => self.error(b, "a hole outside a constructor's fields"),
            Atom::NoToken => self.error(b, "no memory given for other than a token"),
            _ => {}
        }
        self.low.atom_layout(self.f, a)
    }

    /// Checks atoms `args` against `want`, one layout per atom.
    fn args(
        &mut self,
        b: BlockId,
        args: &[Atom],
        want: &[impl Copy + Into<Option<Layout>>],
        what: &str,
        scope: &Scope,
    ) {
        if args.len() != want.len() {
            self.error(b, format!("{what} with {} operands for {}", args.len(), want.len()));
        }
        for (&a, &w) in args.iter().zip(want) {
            let got = self.atom(b, a, scope);
            if let Some(w) = w.into()
                && got != w
            {
                self.error(b, format!("{what} given {got:?} where it takes {w:?}"));
            }
        }
    }

    /// [`Checker::args`] of a call or jump into a function's entry, the last `tokens` of which may
    /// be no memory.
    fn pass(&mut self, b: BlockId, args: &[Atom], want: &[Layout], tokens: u32, what: &str, scope: &Scope) {
        let mut plain = args.to_vec();
        for a in plain.iter_mut().rev().take(tokens as usize) {
            if *a == Atom::NoToken {
                *a = Atom::Imm(0);
            }
        }
        self.args(b, &plain, want, what, scope);
    }

    /// The layouts of the entry parameters of function `g`.
    fn entry(&self, g: FuncId) -> Vec<Layout> {
        let g = &self.low.funcs[g];
        g.params(BlockId::ENTRY).iter().map(|&v| self.low.layouts[g.vars[v].layout]).collect()
    }

    /// Checks `let var = op` in block `b`.
    fn op(&mut self, b: BlockId, op: Op, var: VarId, scope: &Scope) {
        let f = self.f;
        let layout = self.low.layouts[f.vars[var].layout];
        let result = match op {
            Op::Prim(p, args) => {
                let info = p.info();
                self.args(b, f.atoms(args), &info.operands(), "a primitive", scope);
                if op.lists() {
                    self.results(b, var, &LIST[1..], "a primitive");
                }
                info.result.layout()
            }
            Op::Call(g, args) => {
                let want = self.entry(g);
                self.pass(b, f.atoms(args), &want, self.low.funcs[g].tokens, "a call", scope);
                let ret: Vec<Layout> =
                    self.low.funcs[g].ret.iter().map(|&l| self.low.layouts[l]).collect();
                self.results(b, var, &ret[1..], &format!("{g:?}"));
                Some(ret[0])
            }
            Op::Apply(func, args) => {
                if self.atom(b, func, scope) != Layout::Ptr || args.len == 0 {
                    self.error(b, "an application of a scalar or to no arguments");
                }
                for &a in f.atoms(args) {
                    self.atom(b, a, scope);
                }
                None
            }
            Op::Closure(g, captures) => {
                let callee = &self.low.funcs[g];
                let want = self.entry(g);
                let want = &want[..(callee.captured as usize).min(want.len())];
                self.args(b, f.atoms(captures), want, "a closure", scope);
                if callee.arity() == 0 || callee.ret.len() != 1 {
                    self.error(b, "a closure of a function taking no arguments or giving several");
                }
                self.fields(b, want, "a closure's captures");
                Some(Layout::Ptr)
            }
            Op::Take(of, fields) => {
                let mut ok = self.atom(b, Atom::Var(of), scope) == Layout::Ptr;
                for &a in f.atoms(fields) {
                    ok &= a == Atom::Hole || self.atom(b, a, scope) == Layout::Ptr;
                }
                if !ok {
                    self.error(b, "a take of or into a scalar");
                }
                Some(Layout::Ptr)
            }
            Op::Con(tag, fields) | Op::Reuse { tag, fields, .. } => {
                if let Op::Reuse { token, .. } = op {
                    self.atom(b, Atom::Var(token), scope);
                }
                let layouts: Vec<Layout> = f
                    .atoms(fields)
                    .iter()
                    .map(|&a| if a == Atom::Hole { Layout::Ptr } else { self.atom(b, a, scope) })
                    .collect();
                if tag as usize >= MAX_CTORS || layouts.is_empty() {
                    self.error(b, "a constructor past the header's tag, or with no fields");
                }
                self.fields(b, &layouts, "a constructor's fields");
                Some(Layout::Ptr)
            }
            Op::Item { block, at, slot, cell } | Op::Out { block, at, slot, cell } => {
                self.args(b, &[block, at], &LIST, "an item", scope);
                if slot >= cell.width || (slot < cell.pointers) != (layout == Layout::Ptr) {
                    self.error(b, "an item past its element, or of the wrong kind");
                }
                if matches!(op, Op::Out { .. }) && slot >= cell.pointers {
                    self.error(b, "a scalar moved out");
                }
                None
            }
            Op::Lend(block, at) | Op::More(block, at) => {
                self.args(b, &[block, at], &LIST, "a list written in place", scope);
                Some(Layout::Int)
            }
            Op::Put(cell, args) => {
                let (to, words) = f.atoms(args).split_at(2.min(args.len as usize));
                self.args(b, to, &LIST, "a list written in place", scope);
                self.elements(b, cell, words, scope);
                if words.len() != cell.width as usize {
                    self.error(b, "several elements written in place at once");
                }
                Some(Layout::Int)
            }
            Op::Cut(args) => {
                let want = [Layout::Ptr, Layout::Int, Layout::Ptr, Layout::Int];
                self.args(b, f.atoms(args), &want, "the end of a list", scope);
                self.results(b, var, &LIST[1..], "a list");
                Some(Layout::Ptr)
            }
            Op::Seek(block, at, i) => {
                let want = [Layout::Ptr, Layout::Int, Layout::Int];
                self.args(b, &[block, at, i], &want, "a place in a list", scope);
                self.results(b, var, &LIST[1..], "a place in a list");
                Some(Layout::Ptr)
            }
            Op::Append(_, args) => {
                let want = [Layout::Ptr, Layout::Int, Layout::Ptr, Layout::Int];
                self.args(b, f.atoms(args), &want, "two lists", scope);
                self.results(b, var, &LIST[1..], "a list");
                Some(Layout::Ptr)
            }
            Op::Set(cell, args) | Op::Push(cell, args) => {
                let want = [Layout::Ptr, Layout::Int, Layout::Int];
                let want = &want[..if matches!(op, Op::Set(..)) { 3 } else { 2 }];
                let (list, words) = f.atoms(args).split_at(want.len().min(args.len as usize));
                self.args(b, list, want, "a list written to", scope);
                self.elements(b, cell, words, scope);
                if words.len() != cell.width as usize {
                    self.error(b, "several elements written to a list at once");
                }
                self.results(b, var, &LIST[1..], "a list");
                Some(Layout::Ptr)
            }
            Op::Next(_, block, at) | Op::After(block, at) => {
                self.args(b, &[block, at], &LIST, "what follows an element", scope);
                Some(if matches!(op, Op::Next(..)) { Layout::Ptr } else { Layout::Int })
            }
            Op::Cons(cell, args) => {
                let atoms = f.atoms(args);
                let (words, list) = atoms.split_at(atoms.len().saturating_sub(2));
                self.elements(b, cell, words, scope);
                self.args(b, list, &LIST, "the rest of a list", scope);
                self.results(b, var, &LIST[1..], "a list");
                Some(Layout::Ptr)
            }
            Op::Add(cell, args) => {
                let (to, words) = f.atoms(args).split_first().map_or((None, &[][..]), |(&to, w)| (Some(to), w));
                if to.is_none_or(|to| self.atom(b, to, scope) != Layout::Ptr) {
                    self.error(b, "elements added to no list");
                }
                self.elements(b, cell, words, scope);
                Some(Layout::Ptr)
            }
            Op::Built(args) => {
                let want = [Layout::Ptr, Layout::Ptr, Layout::Int];
                self.args(b, f.atoms(args), &want, "the end of a list", scope);
                self.results(b, var, &LIST[1..], "a list");
                Some(Layout::Ptr)
            }
            // Whether it follows its call is for the call to check ([`Checker::results`]).
            Op::Result(..) => None,
            Op::Root => Some(Layout::Slot),
            Op::Filled(root) => {
                if self.atom(b, root, scope) != Layout::Slot {
                    self.error(b, "what fills other than a place");
                }
                Some(Layout::Ptr)
            }
            Op::Slot(of, _) => {
                if self.atom(b, Atom::Var(of), scope) != Layout::Ptr {
                    self.error(b, "the address of a scalar's field");
                }
                Some(Layout::Slot)
            }
            Op::Field(of, _) | Op::Tag(of, _) | Op::Sole(of) => {
                if self.atom(b, of, scope) != Layout::Ptr {
                    self.error(b, "a field or tag read from a scalar");
                }
                matches!(op, Op::Tag(..) | Op::Sole(_)).then_some(Layout::Int)
            }
            Op::Global(g) => Some(self.low.layouts[self.low.globals[g].layout]),
            Op::Fail => None,
        };
        if result.is_some_and(|r| r != layout) {
            self.error(b, format!("{var:?} is held as {layout:?}, its value as {result:?}"));
        }
    }

    /// Checks `words`, one or more elements of a list of `cell`s.
    fn elements(&mut self, b: BlockId, cell: Cell, words: &[Atom], scope: &Scope) {
        let layouts: Vec<Layout> = words.iter().map(|&a| self.atom(b, a, scope)).collect();
        let width = cell.width.max(1) as usize;
        let row = |row: &[Layout]| {
            row.iter().zip(0..).all(|(&l, k)| (l == Layout::Ptr) == (k < cell.pointers))
        };
        if cell.width == 0 || cell.width as usize > MAX_POINTERS || cell.pointers > cell.width {
            self.error(b, "elements past a block's header");
        }
        if layouts.is_empty() || layouts.len() % width != 0 || !layouts.chunks(width).all(row) {
            self.error(b, "elements not of their list's kind");
        }
    }

    /// Checks that the results after its first of what binds `var` in `b`, held as `want`, are taken
    /// after it in order, before anything else gives results, and that no other are taken from it.
    fn results(&mut self, b: BlockId, var: VarId, want: &[Layout], what: &str) {
        let (f, low) = (self.f, self.low);
        let of = |s: &Stmt| match *s {
            Stmt::Let { var: r, op: Op::Result(call, k) } if call == var => Some((r, k)),
            _ => None,
        };
        let after = f.stmts(b).iter().skip_while(|s| !matches!(s, Stmt::Let { var: v, .. } if *v == var));
        // They are the last ones given: nothing else that gives some may come before they are taken.
        let gives = |s: &&Stmt| matches!(s, Stmt::Let { op, .. }
            if op.lists() || matches!(op, Op::Call(..) | Op::Apply(..)));
        let follow = after.skip(1).take_while(|s| !gives(s)).filter_map(of);
        let held = |(r, k): (VarId, u32)| (k, low.layouts[f.vars[r].layout]);
        let want: Vec<(u32, Layout)> = (1..).zip(want.iter().copied()).collect();
        let taken = f.stmts.iter().filter_map(of).count();
        if taken != want.len() || !follow.map(held).eq(want) {
            self.error(b, format!("the results of {what} are not all taken after it"));
        }
    }

    /// Checks an object's slots ([`slots`]).
    fn fields(&mut self, b: BlockId, layouts: &[Layout], what: &str) {
        if let Some(message) = slots(layouts, what) {
            self.error(b, message);
        }
    }

    /// Checks how block `b` ends.
    fn end(&mut self, b: BlockId, scope: &Scope) {
        let f = self.f;
        match f.blocks[b].end {
            End::Return(results) => {
                let want: Vec<Layout> = f.ret.iter().map(|&l| self.low.layouts[l]).collect();
                self.args(b, f.atoms(results), &want, "a return", scope);
            }
            End::Jump(to, args) => {
                let entered = to != BlockId::ENTRY && scope.open[to.index()];
                let declared = f.blocks[to].scope.is_some_and(|(p, _)| scope.open[p.index()]);
                if entered || !(to == BlockId::ENTRY || declared) {
                    self.error(b, format!("a jump to {to:?}, out of scope"));
                }
                let want: Vec<Layout> =
                    f.params(to).iter().map(|&v| self.low.layouts[f.vars[v].layout]).collect();
                let tokens = if to == BlockId::ENTRY { f.tokens } else { 0 };
                self.pass(b, f.atoms(args), &want, tokens, "a jump", scope);
            }
            End::Switch { on, arms, default } => {
                if self.atom(b, on, scope) != Layout::Int {
                    self.error(b, "a switch on other than an integer");
                }
                let arms = f.arms(arms);
                let mut values: Vec<i64> = arms.iter().map(|&(v, _)| v).collect();
                values.sort_unstable();
                values.dedup();
                if values.len() != arms.len() {
                    self.error(b, "a switch with two arms for one value");
                }
                let len = f.blocks[b].stmts.len;
                for to in arms.iter().map(|&(_, to)| to).chain(default) {
                    if f.blocks[to].scope != Some((b, len)) || !f.params(to).is_empty() {
                        self.error(b, format!("a switch to {to:?}, not one of its own arms"));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use nuni_base::{ByteRange, FileId, IndexVec, NO_NAME, Range};
    use nuni_core::{Layout, Prim, StrId};
    use nuni_ir::ModuleName;

    use super::*;
    use nuni_core::Site;

    use crate::ir::{Block, Const, ConstId, Func, Global, GlobalId, Place, Shape, Var};

    /// Slot `slot` of the constructor the tests make: a pointer-like field, then an integer.
    pub(crate) fn place(slot: u32) -> Place {
        Place { slot, shape: Shape { tag: 1, fields: 2, pointers: 1 }, sure: false }
    }

    /// A function, built block by block.
    pub(crate) struct Build {
        pub(crate) f: Func,
    }

    impl Build {
        pub(crate) fn new(captured: u32, ret: Layout, low: &mut Low) -> Self {
            let site = Site {
                name: NO_NAME,
                home: ModuleName { author: NO_NAME, project: NO_NAME, module: NO_NAME },
                file: FileId(0),
                span: ByteRange::default(),
            };
            let ret = vec![low.layouts.intern(ret)];
            let f = Func {
                site,
                captured,
                borrowed: Vec::new(),
                tokens: 0,
                ret,
                vars: IndexVec::new(),
                blocks: IndexVec::new(),
                stmts: Vec::new(),
                atoms: Vec::new(),
                params: Vec::new(),
                arms: Vec::new(),
            };
            Build { f }
        }

        pub(crate) fn var(&mut self, layout: Layout, low: &mut Low) -> VarId {
            let layout = low.layouts.intern(layout);
            self.f.vars.push(Var { name: NO_NAME, layout })
        }

        pub(crate) fn atoms(&mut self, items: &[Atom]) -> Range<Atom> {
            atoms(&mut self.f, items)
        }

        /// A block of `params` declared in `scope`, its `lets` and `end`.
        fn block(
            &mut self,
            params: &[VarId],
            scope: Option<(BlockId, u32)>,
            lets: &[(VarId, Op)],
            end: End,
        ) -> BlockId {
            let stmts: Vec<Stmt> = lets.iter().map(|&(var, op)| Stmt::Let { var, op }).collect();
            self.block_of(params, scope, &stmts, end)
        }

        /// A block of `params` declared in `scope`, its `stmts` and `end`.
        pub(crate) fn block_of(
            &mut self,
            params: &[VarId],
            scope: Option<(BlockId, u32)>,
            stmts: &[Stmt],
            end: End,
        ) -> BlockId {
            let params = Range::push(&mut self.f.params, params.iter().copied());
            let stmts = Range::push(&mut self.f.stmts, stmts.iter().copied());
            self.f.blocks.push(Block { params, stmts, end, scope })
        }
    }

    /// A valid program: `f x s` adds, builds, switches on a tag, loops to its entry, applies
    /// a closure of `g` and reads a global; `g` returns its capture; a global's `init`.
    fn program() -> Low {
        use Layout::{Int, Ptr};
        let mut low = Low::default();
        let mut b = Build::new(0, Int, &mut low);
        let (x, s) = (b.var(Int, &mut low), b.var(Ptr, &mut low));
        let (y, c, t, cl, ap, gv) = (
            b.var(Int, &mut low),
            b.var(Ptr, &mut low),
            b.var(Int, &mut low),
            b.var(Ptr, &mut low),
            b.var(Ptr, &mut low),
            b.var(Ptr, &mut low),
        );
        let (r, z) = (b.var(Int, &mut low), b.var(Int, &mut low));
        let add = b.atoms(&[Atom::Var(x), Atom::Int(1)]);
        let con = b.atoms(&[Atom::Var(s), Atom::Var(y)]);
        let caps = b.atoms(&[Atom::Var(s)]);
        let args = b.atoms(&[Atom::Int(2)]);
        let stmts = [
            (y, Op::Prim(Prim::Add, add)),
            (c, Op::Con(1, con)),
            (t, Op::Tag(Atom::Var(c), None)),
            (cl, Op::Closure(FuncId(1), caps)),
            (ap, Op::Apply(Atom::Var(cl), args)),
            (gv, Op::Global(GlobalId(0))),
        ];
        b.f.arms = vec![(0, BlockId(2))];
        let arms = Range::new(0, 1);
        let switch = End::Switch { on: Atom::Var(t), arms, default: Some(BlockId(3)) };
        b.block(&[x, s], None, &stmts, switch);
        let returned = b.atoms(&[Atom::Var(r)]);
        let k = b.block(&[r], Some((BlockId::ENTRY, 6)), &[], End::Return(returned));
        let to_k = b.atoms(&[Atom::Var(z)]);
        let field = [(z, Op::Field(Atom::Var(c), place(1)))];
        b.block(&[], Some((BlockId::ENTRY, 6)), &field, End::Jump(k, to_k));
        let again = b.atoms(&[Atom::Var(y), Atom::Var(s)]);
        b.block(&[], Some((BlockId::ENTRY, 6)), &[], End::Jump(BlockId::ENTRY, again));
        low.funcs.push(b.f);

        let mut g = Build::new(1, Ptr, &mut low);
        let (cap, a) = (g.var(Ptr, &mut low), g.var(Int, &mut low));
        let returned = g.atoms(&[Atom::Var(cap)]);
        g.block(&[cap, a], None, &[], End::Return(returned));
        low.funcs.push(g.f);

        let mut init = Build::new(0, Ptr, &mut low);
        let returned = init.atoms(&[Atom::Str(StrId(0))]);
        init.block(&[], None, &[], End::Return(returned));
        let init = low.funcs.push(init.f);
        let site = low.funcs[init].site;
        let layout = low.layouts.intern(Ptr);
        low.globals.push(Global { site, layout, init, recursive: false });
        low.roots = vec![Top::Func(FuncId(0)), Top::Global(GlobalId(0))];
        low
    }

    /// The program with statement `k` of `f` replaced.
    fn with_stmt(k: usize, op: impl Fn(&mut Func) -> Op) -> Low {
        with(program(), k, op)
    }

    /// `low` with statement `k` of `f` replaced.
    fn with(mut low: Low, k: usize, op: impl Fn(&mut Func) -> Op) -> Low {
        let f = &mut low.funcs[FuncId(0)];
        let Stmt::Let { var, .. } = f.stmts[k] else { unreachable!("a let") };
        f.stmts[k] = Stmt::Let { var, op: op(f) };
        low
    }

    /// The program with statement `k` of `f` replaced by `stmt`.
    fn with_stmt_as(k: usize, stmt: Stmt) -> Low {
        let mut low = program();
        low.funcs[FuncId(0)].stmts[k] = stmt;
        low
    }

    fn atoms(f: &mut Func, items: &[Atom]) -> Range<Atom> {
        Range::push(&mut f.atoms, items.iter().copied())
    }

    /// Prepend a (String, Int), take it apart and rebuild it in front of the tail.
    /// The two list results carry their positions through separate Result bindings.
    pub(crate) fn list_program(edit: impl FnOnce(&mut Build, &mut Vec<Stmt>)) -> Low {
        use Atom::Var as V;
        use Layout::{Int, Ptr};
        let mut low = Low::default();
        let mut b = Build::new(0, Ptr, &mut low);
        b.f.ret.push(low.layouts.intern(Int));
        let [s, tail, pos, block, at, head, number, next, after, builder, out, end] =
            [Ptr, Ptr, Int, Ptr, Int, Ptr, Int, Ptr, Int, Ptr, Ptr, Int]
                .map(|l| b.var(l, &mut low));
        let start = b.var(Ptr, &mut low);
        let cell = Cell { width: 2, pointers: 1 };
        let item = |slot| Op::Item { block: V(block), at: V(at), slot, cell };
        let bind = |var, op| Stmt::Let { var, op };
        let mut stmts = vec![
            bind(block, Op::Cons(cell, b.atoms(&[V(s), Atom::Int(7), V(tail), V(pos)]))),
            bind(at, Op::Result(block, 1)),
            bind(head, item(0)),
            bind(number, item(1)),
            bind(next, Op::Next(cell, V(block), V(at))),
            bind(after, Op::After(V(block), V(at))),
            Stmt::Pass { block, at: V(at), cell, kept: b.atoms(&[V(head), V(next)]) },
            bind(builder, Op::Add(cell, b.atoms(&[V(start), V(head), V(number)]))),
            bind(out, Op::Built(b.atoms(&[V(builder), V(next), V(after)]))),
            bind(end, Op::Result(out, 1)),
        ];
        edit(&mut b, &mut stmts);
        let results = b.atoms(&[V(out), V(end)]);
        b.block_of(&[s, tail, pos, start], None, &stmts, End::Return(results));
        low.roots.push(Top::Func(low.funcs.push(b.f)));
        low
    }

    #[test]
    fn list_operations_check() {
        assert_eq!(check(&list_program(|_, _| {})), Ok(()));
        // A pass may discard an element pointer, but must retain the next block.
        let discarded = list_program(|b, stmts| {
            let Stmt::Pass { kept, .. } = &mut stmts[6] else { unreachable!() };
            *kept = b.atoms(&[Atom::Hole, Atom::Var(VarId(7))]);
        });
        assert_eq!(check(&discarded), Ok(()));
    }

    #[test]
    fn list_reads_and_results_are_checked() {
        let cell = Cell { width: 2, pointers: 1 };
        let (ptr, int) = (Atom::Imm(NIL), Atom::Int(0));
        let item = |block, at, slot| Op::Item { block, at, slot, cell };
        let bad = [
            (2, item(int, int, 0), "an item given Int"),
            (2, item(ptr, ptr, 0), "an item given Ptr"),
            (2, item(ptr, int, 2), "an item past its element"),
            (2, item(ptr, int, 1), "of the wrong kind"),
            (3, item(ptr, int, 0), "of the wrong kind"),
            (4, Op::Next(cell, int, int), "what follows an element given Int"),
            (4, Op::Next(cell, ptr, ptr), "what follows an element given Ptr"),
            (5, Op::After(int, int), "what follows an element given Int"),
            (5, Op::After(ptr, ptr), "what follows an element given Ptr"),
            (4, Op::After(ptr, int), "held as Ptr, its value as Some(Int)"),
            (5, Op::Next(cell, ptr, int), "held as Int, its value as Some(Ptr)"),
            (1, Op::Result(VarId(3), 2), "the results of a list"),
            (9, Op::Result(VarId(10), 0), "the results of a list"),
            (2, item(Atom::Var(VarId(99)), int, 0), "outside the function's arrays"),
        ];
        for (i, op, rule) in bad {
            let low = with(list_program(|_, _| {}), i, |_| op);
            let errors = check(&low).expect_err(rule);
            assert!(errors.iter().any(|e| e.message.contains(rule)), "{op:?}: {errors:?}");
        }
    }

    #[test]
    fn list_writes_and_passes_are_checked() {
        let cell = Cell { width: 2, pointers: 1 };
        let (p, i) = (Atom::Imm(NIL), Atom::Int(0));
        let header = "elements past a block's header";
        let element = "elements not of their list's kind";
        let pass = "a pass that keeps other than";
        let bad: &[(usize, Cell, &[Atom], &str)] = &[
            (0, Cell { width: 0, pointers: 0 }, &[i, p, i], header),
            (0, Cell { width: MAX_POINTERS as u32 + 1, pointers: 0 }, &[i, p, i], header),
            (7, Cell { width: 1, pointers: 2 }, &[p, p], header),
            (0, cell, &[p, i], element),
            (0, cell, &[p, p, i], element),
            (0, cell, &[p, i, i, p, p, i], element),
            (0, cell, &[p, i, i, i], "the rest of a list given Int"),
            (0, cell, &[p, i, p, p], "the rest of a list given Ptr"),
            (0, cell, &[p], "the rest of a list with 1 operands"),
            (7, cell, &[], "elements added to no list"),
            (7, cell, &[i, p, i], "elements added to no list"),
            (7, cell, &[p], element),
            (7, cell, &[p, p], element),
            (7, cell, &[p, p, i, p, p], element),
            (8, cell, &[p, p], "the end of a list with 2 operands"),
            (8, cell, &[i, p, i], "the end of a list given Int"),
            (8, cell, &[p, i, i], "the end of a list given Int"),
            (8, cell, &[p, p, p], "the end of a list given Ptr"),
            (6, cell, &[p], pass),
            (6, cell, &[p, p, p], pass),
            (6, cell, &[p, Atom::Hole], pass),
            (6, cell, &[i, p], pass),
            (6, cell, &[p, i], pass),
        ];
        for &(index, cell, args, rule) in bad {
            let low = list_program(|b, stmts| {
                let a = b.atoms(args);
                match &mut stmts[index] {
                    Stmt::Let { op: op @ Op::Cons(..), .. } => *op = Op::Cons(cell, a),
                    Stmt::Let { op: op @ Op::Add(..), .. } => *op = Op::Add(cell, a),
                    Stmt::Let { op: op @ Op::Built(..), .. } => *op = Op::Built(a),
                    Stmt::Pass { kept, .. } => *kept = a,
                    _ => unreachable!(),
                }
            });
            let errors = check(&low).expect_err(rule);
            assert!(errors.iter().any(|e| e.message.contains(rule)), "{rule}: {errors:?}");
        }
        for (block, at, rule) in [
            (VarId(2), i, "a pass given Int"),
            (VarId(3), p, "a pass given Ptr"),
            (VarId(99), i, "outside the function's arrays"),
        ] {
            let low = list_program(|b, stmts| {
                stmts[6] = Stmt::Pass { block, at, cell, kept: b.atoms(&[p, p]) };
            });
            let errors = check(&low).expect_err(rule);
            assert!(errors.iter().any(|e| e.message.contains(rule)), "{rule}: {errors:?}");
        }
    }

    #[test]
    fn a_constant_constructor_must_have_fields() {
        let mut low = Low::default();
        low.consts.push(Const { kind: ConstKind::Con(0), fields: Vec::new() });
        let errors = check(&low).expect_err("an empty constructor");
        assert!(errors.iter().any(|e| e.message.contains("or has no fields")), "{errors:?}");
    }

    #[test]
    fn a_list_constants_pointer_count_must_match_its_elements() {
        let mut low = Low::default();
        low.consts.push(Const {
            kind: ConstKind::List(Cell { width: 1, pointers: 1 }, Atom::Imm(NIL)),
            fields: vec![Atom::Int(7)],
        });
        check(&low).expect_err("a scalar in the pointer prefix");
    }

    #[test]
    fn list_constants_hold_complete_elements_and_end_in_an_earlier_list_or_nil() {
        let cell = Cell { width: 2, pointers: 1 };
        let nil = Atom::Imm(NIL);
        let pair = [nil, Atom::Int(1)];
        let mut low = Low::default();
        let tail =
            low.consts.push(Const { kind: ConstKind::List(cell, nil), fields: pair.to_vec() });
        let head = low
            .consts
            .push(Const { kind: ConstKind::List(cell, Atom::Const(tail)), fields: pair.repeat(2) });
        assert_eq!(check(&low), Ok(()));
        for (next, fields) in [
            (Atom::Const(head), pair.to_vec()),
            (Atom::Int(0), pair.to_vec()),
            (nil, vec![]),
            (nil, vec![nil]),
        ] {
            low.consts[head] = Const { kind: ConstKind::List(cell, next), fields };
            let errors = check(&low).expect_err("malformed list constant");
            assert!(errors.iter().any(|e| e.message.contains("is no list")), "{errors:?}");
        }
    }

    #[test]
    fn a_valid_program_checks() {
        assert_eq!(check(&program()), Ok(()));
    }

    #[test]
    fn each_broken_rule_is_reported() {
        let x = Atom::Var(VarId(0));
        let s = Atom::Var(VarId(1));
        let set_end = |b: u32, end: End| {
            let mut low = program();
            low.funcs[FuncId(0)].blocks[BlockId(b)].end = end;
            low
        };
        let broken: Vec<(&str, Low)> = vec![
            ("used out of its scope", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let again = atoms(f, &[Atom::Var(VarId(8)), s]);
                f.blocks[BlockId(3)].end = End::Jump(BlockId::ENTRY, again);
                low
            }),
            ("bound twice", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let Stmt::Let { op, .. } = f.stmts[1] else { unreachable!("a let") };
                f.stmts[1] = Stmt::Let { var: VarId(2), op };
                low
            }),
            (
                "a primitive given Ptr where it takes Int",
                with_stmt(0, |f| Op::Prim(Prim::Add, atoms(f, &[s, Atom::Int(1)]))),
            ),
            ("a call with 1 operands for 2", with_stmt(5, |f| Op::Call(FuncId(0), atoms(f, &[x])))),
            (
                "held as Ptr, its value as Some(Int)",
                with_stmt(5, |f| Op::Call(FuncId(0), atoms(f, &[x, s]))),
            ),
            (
                "a closure with 0 operands for 1",
                with_stmt(3, |f| Op::Closure(FuncId(1), atoms(f, &[]))),
            ),
            ("an application of a scalar", with_stmt(4, |f| Op::Apply(x, atoms(f, &[x])))),
            (
                "not pointer-like first",
                with_stmt(1, |f| Op::Con(1, atoms(f, &[Atom::Var(VarId(2)), s]))),
            ),
            ("past the header's tag", with_stmt(1, |f| Op::Con(256, atoms(f, &[s])))),
            ("read from a scalar", with_stmt(2, |_| Op::Tag(x, None))),
            ("a hole outside a constructor's fields", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let hole = atoms(f, &[Atom::Hole]);
                f.blocks[BlockId(1)].end = End::Return(hole);
                low
            }),
            (
                "a store given Int where it takes Slot",
                with_stmt_as(5, Stmt::Store { slot: VarId(0), value: s }),
            ),
            ("a return given Ptr where it takes Int", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let s = atoms(f, &[s]);
                f.blocks[BlockId(1)].end = End::Return(s);
                low
            }),
            ("the results of FuncId(1) are not all taken", {
                let mut low = program();
                let int = low.layouts.intern(Layout::Int);
                low.funcs[FuncId(1)].ret.push(int);
                with(low, 5, |f| Op::Call(FuncId(1), atoms(f, &[s, x])))
            }),
            ("a jump to BlockId(2), out of scope", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let none = atoms(f, &[]);
                f.blocks[BlockId(2)].end = End::Jump(BlockId(2), none);
                low
            }),
            (
                "a jump with 1 operands for 2",
                set_end(3, End::Jump(BlockId::ENTRY, Range::new(0, 1))),
            ),
            ("a switch on other than an integer", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let End::Switch { arms, default, .. } = f.blocks[BlockId::ENTRY].end else {
                    unreachable!()
                };
                f.blocks[BlockId::ENTRY].end = End::Switch { on: s, arms, default };
                low
            }),
            ("two arms for one value", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                f.arms = vec![(0, BlockId(2)), (0, BlockId(3))];
                let on = Atom::Var(VarId(4));
                f.blocks[BlockId::ENTRY].end =
                    End::Switch { on, arms: Range::new(0, 2), default: None };
                low
            }),
            ("not one of its own arms", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let on = Atom::Var(VarId(4));
                let arms = Range::new(0, 1);
                f.blocks[BlockId::ENTRY].end = End::Switch { on, arms, default: Some(BlockId(1)) };
                low
            }),
            ("BlockId(3), a switch's arm, is entered otherwise too", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let none = atoms(f, &[]);
                f.blocks[BlockId(2)].end = End::Jump(BlockId(3), none);
                low
            }),
            ("outside the tree of blocks", {
                let mut low = program();
                low.funcs[FuncId(0)].blocks[BlockId(2)].scope = Some((BlockId(2), 0));
                low
            }),
            ("outside the function's arrays", {
                let mut low = program();
                low.funcs[FuncId(0)].atoms.push(Atom::Var(VarId(99)));
                low
            }),
            ("a loop that does not pass through the entry", {
                let mut low = program();
                let f = &mut low.funcs[FuncId(0)];
                let none = atoms(f, &[]);
                f.blocks[BlockId(2)].end = End::Jump(BlockId(3), none);
                f.blocks[BlockId(3)].end = End::Jump(BlockId(2), none);
                low
            }),
            ("holds a variable, a hole or a constant not before it", {
                let mut low = program();
                low.consts
                    .push(Const { kind: ConstKind::Con(0), fields: vec![Atom::Const(ConstId(0))] });
                low
            }),
            ("is past the header's tag", {
                let mut low = program();
                low.consts.push(Const {
                    kind: ConstKind::Con(MAX_CTORS as u32),
                    fields: vec![Atom::Int(1)],
                });
                low
            }),
            ("a constant's fields are not pointer-like first", {
                let mut low = program();
                low.consts.push(Const {
                    kind: ConstKind::Con(0),
                    fields: vec![Atom::Int(1), Atom::Imm(0)],
                });
                low
            }),
            ("a constant's fields hold 256 pointers", {
                let mut low = program();
                low.consts.push(Const {
                    kind: ConstKind::Con(0),
                    fields: vec![Atom::Imm(0); MAX_POINTERS + 1],
                });
                low
            }),
            ("a global's function", {
                let mut low = program();
                low.globals[GlobalId(0)].layout = low.layouts.intern(Layout::Int);
                low
            }),
        ];
        for (rule, low) in broken {
            let errors = check(&low).expect_err(rule);
            assert!(
                errors.iter().any(|e| e.message.contains(rule)),
                "{rule}: {:?}",
                errors.iter().map(|e| &e.message).collect::<Vec<_>>()
            );
        }
    }
}
