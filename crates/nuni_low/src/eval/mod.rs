//! The Low interpreter: runs final Low, the program the C emitter prints, as the binary does,
//! so the differential (B-I4) judges every pass between monomorphic Core and C.
//!
//! The program's globals are computed in order, then the first root, if it is a global, is
//! printed with a newline. A call's frame is an entry of an explicit stack ([`Frame`]) and
//! its variables a window of one value array, so a deep program meets the depth limit, never
//! the Rust stack's (B-I5). A call or application whose value its block returns replaces its
//! caller's frame, so loops through calls run in constant depth, as in the Core interpreter.
//! An application of a closure to too few arguments makes a partial application; to too
//! many, it calls the closure and applies the result to the rest ([`Frame::Apply`]).
//!
//! Operations are this interpreter's own ([`primitive`]); objects live in a [`heap`] whose
//! allocation is charged and whose references are counted as the runtime's are. Low's own
//! `dup`s and `drop`s count them, and an application consumes its function and arguments as
//! the runtime's does; at the end the globals are dropped and no object may be left (B-I7). Traps end the run: the program's own, three
//! resource limits ([`Limits`]: fuel counts statements and block ends, depth counts frames),
//! and [`Trap::Internal`] for Low the checker passed but this interpreter cannot run.
//!
//! This module reads Low's data alone, never a pass producing it, so it stays an independent
//! judge of them.

mod heap;
mod primitive;

use nuni_base::{Idx, IndexVec, Range};
use nuni_core::{Limits, Outcome, StrId, Trap};

use crate::ir::{Atom, BlockId, ConstId, ConstKind, End, FuncId, GlobalId, Low, Op, Stmt, Top, VarId};
use heap::{Heap, List, Obj, Value, confused};

/// Runs `low` within the default limits: its globals in order, then prints its first root
/// and a newline if that is a global (a `String`).
pub fn eval(low: &Low) -> Outcome {
    eval_with(low, Limits::default())
}

/// [`eval`] within `limits`.
pub fn eval_with(low: &Low, limits: Limits) -> Outcome {
    let mut m = Machine::new(low, limits);
    match m.program() {
        Ok(output) => Outcome { output, trap: None },
        Err(trap) => Outcome { output: Vec::new(), trap: Some(trap) },
    }
}

/// Where the machine is: a block of a function, the next statement, and the function's window
/// of the value array.
#[derive(Clone, Copy)]
struct At {
    func: FuncId,
    block: BlockId,
    stmt: usize,
    base: usize,
}

/// What a returning call hands its value to.
enum Frame {
    /// Cache a forward reference within a recursive group.
    Global(GlobalId),
    /// The caller, at `at`, binds it to `var`.
    Return { at: At, var: VarId },
    /// An application past its function's arity applies it to the operands from `base`.
    Apply { base: usize },
}

/// What the machine does next.
enum Step {
    /// Run the code at [`Machine::at`].
    Run,
    /// Hand a function's results to the top frame.
    Return(Vec<Value>),
}

struct Machine<'l> {
    low: &'l Low,
    heap: Heap,
    strings: IndexVec<StrId, Value>,
    consts: IndexVec<ConstId, Value>,
    globals: IndexVec<GlobalId, Option<Value>>,
    started: IndexVec<GlobalId, bool>,
    /// The windows of the running calls.
    slots: Vec<Value>,
    frames: Vec<Frame>,
    /// The arguments over-applications have yet to apply.
    operands: Vec<Value>,
    /// The last returned call's results after its first, until its caller takes them.
    results: Vec<Value>,
    at: At,
    fuel: u64,
    depth: usize,
}

impl<'l> Machine<'l> {
    fn new(low: &'l Low, limits: Limits) -> Self {
        let mut heap = Heap::new(limits.memory);
        let strings = (0..low.strings.len())
            .map(|s| heap.place(Obj::Str(low.strings.get(StrId(s as u32)).into())))
            .collect();
        let mut m = Machine {
            low,
            heap,
            strings,
            consts: IndexVec::new(),
            globals: low.globals.iter().map(|_| None).collect(),
            started: low.globals.iter().map(|_| false).collect(),
            slots: Vec::new(),
            frames: Vec::new(),
            operands: Vec::new(),
            results: Vec::new(),
            at: At { func: FuncId(0), block: BlockId::ENTRY, stmt: 0, base: 0 },
            fuel: limits.fuel,
            depth: limits.depth,
        };
        for c in low.consts.iter() {
            let fields: Vec<Value> = c.fields.iter().map(|&a| m.atom(a)).collect();
            let v = m.heap.place(match c.kind {
                ConstKind::Con(tag) => Obj::Con { tag, fields: fields.into() },
                ConstKind::List(cell, next) => {
                    Obj::List(List { cell, words: fields, used: 0, next: (m.atom(next), 0) })
                }
            });
            m.consts.push(v);
        }
        m
    }

    /// The globals, then the output; then the globals are released and every object must be
    /// freed (B-I7).
    fn program(&mut self) -> Result<Vec<u8>, Trap> {
        for (k, global) in self.low.globals.iter_enumerated() {
            if self.globals[k].is_none() {
                self.started[k] = true;
                self.globals[k] = Some(self.run(global.init)?);
            }
        }
        let output = match self.low.roots.first() {
            Some(&Top::Global(main)) => [self.heap.str(self.global(main)?)?, b"\n"].concat(),
            _ => Vec::new(),
        };
        for k in (0..self.globals.len()).rev() {
            let v = self.global(GlobalId::from_usize(k))?;
            self.heap.drop(v)?;
        }
        match self.heap.live() {
            0 => Ok(output),
            n => Err(Trap::Internal(format!("Low eval: {n} objects live at the end (B-I7)"))),
        }
    }

    /// The value of function `f`, which takes no parameters.
    fn run(&mut self, f: FuncId) -> Result<Value, Trap> {
        let mut step = self.enter(f, &[]);
        loop {
            step = match step {
                Step::Run => {
                    self.fuel = self.fuel.checked_sub(1).ok_or(Trap::Fuel)?;
                    self.step()?
                }
                Step::Return(mut results) => match self.frames.pop() {
                    None => return Ok(results[0]),
                    Some(Frame::Global(k)) => {
                        self.globals[k] = Some(results[0]);
                        Step::Return(results)
                    }
                    Some(Frame::Return { at, var }) => {
                        self.at = at;
                        self.set(var, results.remove(0));
                        self.results = results;
                        Step::Run
                    }
                    Some(Frame::Apply { base }) => {
                        let args = self.operands.split_off(base);
                        self.apply(results[0], args)?
                    }
                },
            };
        }
    }

    fn push(&mut self, frame: Frame) -> Result<(), Trap> {
        if self.frames.len() >= self.depth {
            return Err(Trap::Stack);
        }
        self.frames.push(frame);
        Ok(())
    }

    /// Calls `f` on `args`, its entry's parameters, in a window above every other.
    fn enter(&mut self, f: FuncId, args: &[Value]) -> Step {
        let func = &self.low.funcs[f];
        let base = self.slots.len();
        self.slots.resize(base + func.vars.len(), Value::Int(0));
        self.at = At { func: f, block: BlockId::ENTRY, stmt: 0, base };
        // An application gives no tokens.
        let given = args.iter().copied().chain(std::iter::repeat(Value::Token(0)));
        for (&p, a) in func.params(BlockId::ENTRY).iter().zip(given) {
            self.set(p, a);
        }
        Step::Run
    }

    /// Applies `f` to `args`, consuming both, as the runtime does: a partial application's
    /// closure and arguments, or a closure's captures, get references of their own before it
    /// is dropped.
    fn apply(&mut self, mut f: Value, mut args: Vec<Value>) -> Result<Step, Trap> {
        loop {
            match self.heap.obj(f)? {
                Obj::Pap { func, args: held } => {
                    let (func, held) = (*func, held.to_vec());
                    self.unpack(f, held.iter().copied().chain([func]))?;
                    args.splice(0..0, held);
                    f = func;
                }
                Obj::Closure { func, captures } => {
                    let (func, captures) = (*func, captures.to_vec());
                    let arity = self.low.funcs[func].arity();
                    if args.len() < arity {
                        let pap = Obj::Pap { func: f, args: args.into() };
                        return Ok(Step::Return(vec![self.heap.alloc(pap)?]));
                    }
                    self.unpack(f, captures.iter().copied())?;
                    let rest = args.split_off(arity);
                    if !rest.is_empty() {
                        let base = self.operands.len();
                        self.operands.extend(rest);
                        self.push(Frame::Apply { base })?;
                    }
                    return Ok(self.enter(func, &[captures, args].concat()));
                }
                Obj::Con { .. } | Obj::List(_) | Obj::Slice { .. } | Obj::Str(_) => {
                    return Err(confused(f, "a function"));
                }
            }
        }
    }

    /// Takes over what `obj`, which is consumed, holds: each of `held` gets a reference of its
    /// own, then `obj` is dropped.
    fn unpack(&mut self, obj: Value, held: impl IntoIterator<Item = Value>) -> Result<(), Trap> {
        for v in held {
            self.heap.dup(v)?;
        }
        self.heap.drop(obj)
    }

    /// Runs the next statement of the current block, or its end.
    fn step(&mut self) -> Result<Step, Trap> {
        let (low, at) = (self.low, self.at);
        let func = &low.funcs[at.func];
        let stmts = func.stmts(at.block);
        let end = func.blocks[at.block].end;
        let Some(&stmt) = stmts.get(at.stmt) else { return self.end(end) };
        let (var, op) = match stmt {
            Stmt::Let { var, op } => (var, op),
            Stmt::Dup(v) | Stmt::Drop(v) => {
                let v = self.atom(Atom::Var(v));
                if matches!(stmt, Stmt::Dup(_)) { self.heap.dup(v) } else { self.heap.drop(v) }?;
                self.at.stmt += 1;
                return Ok(Step::Run);
            }
            Stmt::Free(token) => {
                self.heap.free(self.atom(Atom::Var(token)))?;
                self.at.stmt += 1;
                return Ok(Step::Run);
            }
            Stmt::Store { slot, value } => {
                let (slot, value) = (self.atom(Atom::Var(slot)), self.atom(value));
                self.heap.store(slot, value)?;
                self.at.stmt += 1;
                return Ok(Step::Run);
            }
            Stmt::Pass { block, at, kept, .. } => {
                let kept: Vec<Value> = func.atoms(kept).iter().map(|&a| self.atom(a)).collect();
                self.heap.pass(self.atom(Atom::Var(block)), self.atom(at), &kept)?;
                self.at.stmt += 1;
                return Ok(Step::Run);
            }
        };
        let values = |m: &Self, args: Range<Atom>| -> Vec<Value> {
            func.atoms(args).iter().map(|&a| m.atom(a)).collect()
        };
        // A call whose value the block returns: its caller's window is done.
        let tail = func.tail_call(at.block, at.stmt);
        let value = match op {
            Op::Call(g, args) => {
                let args = values(self, args);
                self.leave(var, tail)?;
                return Ok(self.enter(g, &args));
            }
            Op::Apply(f, args) => {
                let (f, args) = (self.atom(f), values(self, args));
                self.leave(var, tail)?;
                return self.apply(f, args);
            }
            Op::Prim(p, args) => {
                let args = values(self, args);
                let value = primitive::call(p, &mut self.heap, &args)?;
                if op.lists() {
                    self.results = vec![Value::Int(0)];
                }
                value
            }
            Op::Item { block, at, slot, .. } => self.heap.item(self.atom(block), self.atom(at), slot)?,
            Op::Seek(block, at, i) => {
                let (block, at) = self.heap.seek(self.atom(block), self.atom(at), self.atom(i))?;
                self.results = vec![Value::Int(at)];
                block
            }
            Op::Set(_, args) => {
                let args = values(self, args);
                let (block, at) = self.heap.set(args[0], args[1], args[2], &args[3..])?;
                self.results = vec![at];
                block
            }
            Op::Append(cell, args) => {
                let args = values(self, args);
                let (block, at) = self.heap.append(cell, args[0], args[1], args[2], args[3])?;
                self.results = vec![at];
                block
            }
            Op::Push(cell, args) => {
                let args = values(self, args);
                let (block, at) = self.heap.push_item(cell, args[0], args[1], &args[2..])?;
                self.results = vec![at];
                block
            }
            Op::Lend(block, at) => {
                Value::Int(self.heap.lend(self.atom(block), self.atom(at))?.into())
            }
            Op::More(block, at) => Value::Int(self.heap.more(self.atom(block), self.atom(at))?.into()),
            Op::Out { block, at, slot, .. } => self.heap.out(self.atom(block), self.atom(at), slot)?,
            Op::Put(_, args) => {
                let args = values(self, args);
                self.heap.put(args[0], args[1], &args[2..])?
            }
            Op::Cut(args) => {
                let args = values(self, args);
                let (block, at) = self.heap.cut(args[0], args[1], args[2], args[3])?;
                self.results = vec![at];
                block
            }
            Op::Next(_, block, at) => self.heap.after(self.atom(block), self.atom(at))?.0,
            Op::After(block, at) => Value::Int(self.heap.after(self.atom(block), self.atom(at))?.1),
            Op::Cons(cell, args) => {
                let mut words = values(self, args);
                let rest = words.split_off(words.len() - 2);
                self.results = vec![Value::Int(0)];
                self.heap.cons(cell, words, rest[0], rest[1])?
            }
            Op::Add(cell, args) => {
                let words = values(self, args);
                self.heap.add(cell, words[0], &words[1..])?
            }
            Op::Built(args) => {
                let args = values(self, args);
                let (block, at) = self.heap.built(args[0], args[1], args[2])?;
                self.results = vec![at];
                block
            }
            Op::Closure(g, captures) => {
                let captures = values(self, captures);
                self.heap.alloc(Obj::Closure { func: g, captures: captures.into() })?
            }
            Op::Con(tag, fields) => {
                let fields = values(self, fields);
                self.heap.alloc(Obj::Con { tag, fields: fields.into() })?
            }
            Op::Field(of, place) => self.heap.field(self.atom(of), place.slot)?,
            Op::Take(of, fields) => {
                let fields = values(self, fields);
                self.heap.take(self.atom(Atom::Var(of)), &fields)?
            }
            Op::Reuse { token, tag, fields, .. } => {
                let fields = values(self, fields);
                let obj = Obj::Con { tag, fields: fields.into() };
                self.heap.reuse(self.atom(Atom::Var(token)), obj)?
            }
            Op::Tag(of, lone) => {
                let of = self.atom(of);
                let tag = self.heap.tag(of)?;
                if matches!((of, lone), (Value::Obj(_), Some(k)) if k != tag) {
                    return Err(confused(of, "the only constructor with fields"));
                }
                Value::Int(i64::from(tag))
            }
            Op::Result(_, k) => self.results[k as usize - 1],
            Op::Sole(of) => Value::Int(self.heap.sole(self.atom(of))?.into()),
            Op::Root => self.heap.root(),
            Op::Filled(root) => self.heap.filled(self.atom(root))?,
            Op::Slot(of, slot) => match self.atom(Atom::Var(of)) {
                Value::Obj(k) => Value::Slot(k, slot),
                v => return Err(confused(v, "an object")),
            },
            Op::Global(k) if self.globals[k].is_none() => {
                if self.started[k] {
                    return Err(Trap::Stack);
                }
                self.started[k] = true;
                self.leave(var, false)?;
                self.push(Frame::Global(k))?;
                return Ok(self.enter(low.globals[k].init, &[]));
            }
            Op::Global(k) => self.global(k)?,
            Op::Fail => return Err(Trap::IncompleteMatch),
        };
        self.set(var, value);
        self.at.stmt += 1;
        Ok(Step::Run)
    }

    /// Leaves the current statement for a call binding `var`: in tail position the caller's
    /// window is dropped, as its value is the call's; else the caller waits in a frame.
    fn leave(&mut self, var: VarId, tail: bool) -> Result<(), Trap> {
        if tail {
            self.slots.truncate(self.at.base);
            return Ok(());
        }
        let at = At { stmt: self.at.stmt + 1, ..self.at };
        self.push(Frame::Return { at, var })
    }

    /// Ends the current block.
    fn end(&mut self, end: End) -> Result<Step, Trap> {
        let low = self.low;
        let func = &low.funcs[self.at.func];
        match end {
            End::Return(a) => {
                let results = func.atoms(a).iter().map(|&a| self.atom(a)).collect();
                self.slots.truncate(self.at.base);
                return Ok(Step::Return(results));
            }
            End::Jump(to, args) => {
                let args: Vec<Value> = func.atoms(args).iter().map(|&a| self.atom(a)).collect();
                for (&p, a) in func.params(to).iter().zip(args) {
                    self.set(p, a);
                }
                self.goto(to);
            }
            End::Switch { on, arms, default } => {
                let n = match self.atom(on) {
                    Value::Int(n) => n,
                    v => return Err(confused(v, "an integer")),
                };
                let arm = func.arms(arms).iter().find(|&&(k, _)| k == n).map(|&(_, b)| b);
                let to = arm
                    .or(default)
                    .ok_or_else(|| Trap::Internal(format!("a switch without its value {n}")))?;
                self.goto(to);
            }
        }
        Ok(Step::Run)
    }

    fn goto(&mut self, b: BlockId) {
        self.at.block = b;
        self.at.stmt = 0;
    }

    fn set(&mut self, v: VarId, value: Value) {
        self.slots[self.at.base + v.index()] = value;
    }

    fn atom(&self, a: Atom) -> Value {
        match a {
            Atom::Var(v) => self.slots[self.at.base + v.index()],
            Atom::Int(n) => Value::Int(n),
            Atom::Float(bits) => Value::Float(bits),
            Atom::Imm(k) => Value::Imm(k),
            Atom::Str(s) => self.strings[s],
            Atom::Const(k) => self.consts[k],
            Atom::Hole => Value::Hole,
            Atom::NoToken => Value::Token(0),
        }
    }

    fn global(&self, k: GlobalId) -> Result<Value, Trap> {
        self.globals[k]
            .ok_or_else(|| Trap::Internal(format!("global {} read before it is set", k.0)))
    }
}
