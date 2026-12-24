//! The Core interpreter: an abstract machine with an explicit continuation stack (a CEK
//! machine: Felleisen and Friedman, "Control operators, the SECD-machine, and the
//! λ-calculus", 1986), so a deep program meets the depth limit, never the Rust stack's.
//!
//! It runs any Core, lowered or monomorphic, in elmx's evaluation order: the top-level values the
//! entry reaches, each once, in [`crate::reach`]'s order; in a call the function, then the
//! arguments left to right; a `let`'s value before its body. Primitives come from its own
//! table ([`primitive`]). A closure holds the values of the variables its lambda uses but does
//! not bind; a call to it runs in a window of the value stack with a slot per variable of its
//! body, those captures written in. A call in tail position replaces its caller's window, so
//! loops run in constant depth. A join point needs no frame: jumps are in tail position, so a jump continues
//! where its join point would return. Values live in an arena ([`heap`]) dropped with the run.
//!
//! Traps end the run ([`Trap`]): the program's own, three resource limits ([`Limits`]), and
//! [`Trap::Internal`] for code this interpreter cannot run (a primitive missing from its table).

mod heap;
mod primitive;

use std::rc::Rc;

use elmx_base::IndexVec;
use elmx_base::hash::FxHashMap as HashMap;
use elmx_base::{Range, Symbol};

use crate::ir::{Arm, Body, Core, DefId, Expr, ExprId, PrimitiveRef, StrId, Test, VarId};
use crate::reach::reach;
use crate::trap::{Outcome, Trap};
use crate::types::Type;
use heap::{Code, Heap, Obj, Value};
use primitive::Primitive;

/// The resource limits of an interpreter's run, each counted in its own units.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Steps: expressions evaluated in Core, statements and block ends in Low.
    pub fuel: u64,
    /// Frames of the interpreter's stack.
    pub depth: usize,
    /// Bytes of the heap, the interpreter's live-data limit.
    pub memory: usize,
}

impl Default for Limits {
    /// Enough for every `tests/programs/` program: 10^9 steps, 2^20 frames, 1 GiB.
    fn default() -> Self {
        Limits { fuel: 1_000_000_000, depth: 1 << 20, memory: 1 << 30 }
    }
}

/// Runs the program whose `main` is `entry`, a `String`: evaluates what it reaches, in
/// [`crate::reach`]'s order, and prints its value and a newline. The program must reach nothing
/// [`crate::reach`] reports.
pub fn eval(core: &Core, entry: DefId) -> Outcome {
    eval_with(core, entry, Limits::default())
}

/// [`eval`] within `limits`.
pub fn eval_with(core: &Core, entry: DefId, limits: Limits) -> Outcome {
    let mut m = Machine::new(core, limits);
    for d in reach(core, &[entry]).order {
        match m.global(d) {
            Ok(v) => m.globals[d] = Some(v),
            Err(trap) => return Outcome { output: Vec::new(), trap: Some(trap) },
        }
    }
    let main = m.globals[entry].expect("the entry is evaluated");
    let output = [m.heap.str(main), b"\n"].concat();
    Outcome { output, trap: None }
}

/// What the machine does next.
enum Step {
    /// Evaluate an expression of the running body.
    Eval(ExprId),
    /// Hand a value to the top frame.
    Return(Value),
}

/// A continuation.
enum Frame {
    /// `node`'s children are being evaluated in order; those done are on the operand stack
    /// from `base`.
    Children { node: ExprId, base: usize },
    /// Only the last argument of a list constructor or list-producing call
    /// remains. Finishing it needs the operands and code, but no local slots.
    FinishList { def: DefId, node: ExprId, base: usize },
    /// A `let`'s value is being evaluated.
    Let { node: ExprId },
    /// A call returns to `def`'s body, its window at `base`.
    Return { def: DefId, base: usize },
    /// An over-applied call returns a function, to be applied to the operands from `base`.
    Apply { base: usize },
}

struct Machine<'c> {
    core: &'c Core,
    heap: Heap<'c>,
    globals: IndexVec<DefId, Option<Value>>,
    /// Each string literal's value, made once.
    strings: IndexVec<StrId, Option<Value>>,
    /// Each primitive's function value, made once.
    primitives: IndexVec<PrimitiveRef, Option<Value>>,
    /// Each of the table's functions as a value, made once.
    functions: HashMap<Primitive, Value>,
    /// Each lambda's captured variables, found once.
    captures: HashMap<(DefId, ExprId), Rc<[VarId]>>,
    /// The value stack: one window per active call.
    slots: Vec<Value>,
    frames: Vec<Frame>,
    operands: Vec<Value>,
    /// The definition whose body runs, and its window.
    def: DefId,
    base: usize,
    fuel: u64,
    depth: usize,
}

impl<'c> Machine<'c> {
    fn new(core: &'c Core, limits: Limits) -> Self {
        Machine {
            core,
            heap: Heap::new(core, limits.memory),
            globals: core.defs.iter().map(|_| None).collect(),
            strings: (0..core.strings.len()).map(|_| None).collect(),
            primitives: core.primitives.iter().map(|_| None).collect(),
            functions: HashMap::default(),
            captures: HashMap::default(),
            slots: Vec::new(),
            frames: Vec::new(),
            operands: Vec::new(),
            def: DefId(0),
            base: 0,
            fuel: limits.fuel,
            depth: limits.depth,
        }
    }

    fn body(&self) -> &'c Body {
        &self.core.defs[self.def].body
    }

    /// Top-level definition `d`'s value.
    fn global(&mut self, d: DefId) -> Result<Value, Trap> {
        self.def = d;
        self.base = 0;
        self.slots.clear();
        self.slots.resize(self.body().vars.len(), Value::Int(0));
        let mut step = Step::Eval(self.body().root);
        loop {
            step = match step {
                Step::Eval(e) => {
                    self.fuel = self.fuel.checked_sub(1).ok_or(Trap::Fuel)?;
                    self.eval(e)?
                }
                Step::Return(v) => match self.frames.pop() {
                    None => return Ok(v),
                    Some(frame) => self.resume(frame, v)?,
                },
            };
        }
    }

    fn slot(&self, v: VarId) -> Value {
        self.slots[self.base + v.0 as usize]
    }

    fn push_frame(&mut self, frame: Frame) -> Result<(), Trap> {
        if self.frames.len() >= self.depth {
            return Err(Trap::Stack);
        }
        self.frames.push(frame);
        Ok(())
    }

    fn eval(&mut self, e: ExprId) -> Result<Step, Trap> {
        let body = self.body();
        Ok(Step::Return(match body.exprs[e] {
            Expr::Int(n) => Value::Int(n),
            Expr::Float(bits) => Value::Float(bits),
            Expr::Char(c) => Value::Char(c),
            Expr::Str(s) => self.string(s)?,
            Expr::Local(v, _) => self.slot(v),
            Expr::Global(d, _) => self.globals[d].expect("a global is evaluated before its users"),
            Expr::Primitive(k) => self.primitive(k)?,
            Expr::Prim(p) => self.function(Primitive::of(p))?,
            Expr::Con { tag, args } if args.len == 0 => {
                let Type::Union(u, _) = self.core.types[body.types[e]] else { unreachable!() };
                Value::Imm(u, tag)
            }
            Expr::Con { .. }
            | Expr::Record { .. }
            | Expr::Update { .. }
            | Expr::App { .. }
            | Expr::Jump { .. } => return self.children(e),
            Expr::Field { of, index, .. } => self.heap.field(self.slot(of), index),
            Expr::Access { of, field } => self.heap.access(self.slot(of), field),
            Expr::Lam { params, .. } => {
                let env: Vec<Value> =
                    self.captures(self.def, e).iter().map(|&v| self.slot(v)).collect();
                self.heap.closure(Code::Lam { def: self.def, lam: e }, params.len, &env)?
            }
            Expr::Let { value, .. } => {
                self.push_frame(Frame::Let { node: e })?;
                return Ok(Step::Eval(value));
            }
            Expr::LetRec { binds, body: b } => {
                self.letrec(binds)?;
                return Ok(Step::Eval(b));
            }
            Expr::Switch { on, arms } => {
                return Ok(Step::Eval(self.select(self.slot(on), body.arms(arms))));
            }
            Expr::Join { body: b, .. } => return Ok(Step::Eval(b)),
            Expr::Fail => return Err(Trap::IncompleteMatch),
            Expr::Unsupported(reason) => {
                return Err(Trap::Internal(format!("unsupported code ({reason:?}) reached")));
            }
        }))
    }

    /// Starts evaluating `node`'s children, or finishes it if it has none.
    fn children(&mut self, node: ExprId) -> Result<Step, Trap> {
        let base = self.operands.len();
        match child(self.body(), node, 0) {
            Some(c) => {
                self.push_frame(Frame::Children { node, base })?;
                Ok(Step::Eval(c))
            }
            None => self.finish(node, base),
        }
    }

    fn resume(&mut self, frame: Frame, v: Value) -> Result<Step, Trap> {
        match frame {
            Frame::Children { node, base } => {
                self.operands.push(v);
                let body = self.body();
                let next = self.operands.len() - base;
                match child(body, node, next) {
                    Some(c) => {
                        // List.cons is an application before specialization and a
                        // constructor after inlining. Keep one pending operation per
                        // element, without a second return frame or a slot window.
                        let finish = matches!(
                            self.frames.last(),
                            Some(Frame::Return { .. } | Frame::FinishList { .. })
                        ) && matches!(
                            body.exprs[node],
                            Expr::App { .. } | Expr::Con { .. }
                        ) && matches!(
                            self.core.types[body.types[node]],
                            Type::Union(crate::UnionId::LIST, _)
                        ) && child(body, node, next + 1).is_none();
                        self.frames.push(if finish {
                            Frame::FinishList { def: self.def, node, base }
                        } else {
                            Frame::Children { node, base }
                        });
                        Ok(Step::Eval(c))
                    }
                    None => self.finish(node, base),
                }
            }
            Frame::FinishList { def, node, base } => {
                self.def = def;
                self.operands.push(v);
                self.finish(node, base)
            }
            Frame::Let { node } => {
                let Expr::Let { var, body, .. } = self.body().exprs[node] else {
                    unreachable!("a let")
                };
                self.slots[self.base + var.0 as usize] = v;
                Ok(Step::Eval(body))
            }
            Frame::Return { def, base } => {
                self.slots.truncate(self.base);
                self.def = def;
                self.base = base;
                Ok(Step::Return(v))
            }
            Frame::Apply { base } => self.apply(v, base),
        }
    }

    /// `node`, its children's values on the operand stack from `base`.
    fn finish(&mut self, node: ExprId, base: usize) -> Result<Step, Trap> {
        let body = self.body();
        match body.exprs[node] {
            Expr::Con { tag, .. } => {
                let Type::Union(u, _) = self.core.types[body.types[node]] else { unreachable!() };
                let v = self.heap.con(u, tag, &self.operands[base..])?;
                self.operands.truncate(base);
                Ok(Step::Return(v))
            }
            Expr::Record { .. } => {
                let Type::Record(names, _) = &self.core.types[body.types[node]] else {
                    unreachable!("a checked record")
                };
                let fields: Vec<(Symbol, Value)> = self
                    .core
                    .by_name(names)
                    .into_iter()
                    .map(|k| (names[k], self.operands[base + k]))
                    .collect();
                self.operands.truncate(base);
                Ok(Step::Return(self.heap.record(&fields)?))
            }
            Expr::Update { of, fields } => {
                let names = body.pairs(fields).map(|(name, _)| name);
                let changes: Vec<(Symbol, Value)> =
                    names.zip(self.operands.drain(base..)).collect();
                Ok(Step::Return(self.heap.update(self.slot(of), &changes)?))
            }
            Expr::App { .. } => {
                let f = self.operands.remove(base);
                self.apply(f, base)
            }
            Expr::Jump { to, .. } => {
                let Expr::Join { params, rhs, .. } = body.exprs[to] else {
                    unreachable!("a join point")
                };
                for (k, p) in body.ids(params).enumerate() {
                    self.slots[self.base + p.0 as usize] = self.operands[base + k];
                }
                self.operands.truncate(base);
                Ok(Step::Eval(rhs))
            }
            _ => unreachable!("only constructors, records, updates, calls and jumps have operands"),
        }
    }

    /// Applies `f` to the operands from `base`, which it takes off the stack.
    fn apply(&mut self, mut f: Value, base: usize) -> Result<Step, Trap> {
        loop {
            let n = self.operands.len() - base;
            let (code, arity, env) = match self.heap.obj(f) {
                Obj::Pap { func, args } => {
                    let args = self.heap.values(args).to_vec();
                    self.operands.splice(base..base, args);
                    f = func;
                    continue;
                }
                Obj::Closure { code, arity, env } => (code, arity as usize, env),
                Obj::Array { .. } | Obj::Con { .. } | Obj::Record { .. } | Obj::Str(_) => {
                    unreachable!("only functions are applied")
                }
            };
            if n < arity {
                let v = self.heap.pap(f, &self.operands[base..])?;
                self.operands.truncate(base);
                return Ok(Step::Return(v));
            }
            let over = n > arity;
            if over {
                self.push_frame(Frame::Apply { base })?;
            }
            return match code {
                Code::Primitive(k) => {
                    let v = k.call(&mut self.heap, &self.operands[base..base + arity])?;
                    self.operands.drain(base..base + arity);
                    Ok(Step::Return(v))
                }
                Code::Lam { def, lam } => {
                    // A call whose value is its caller's: the caller's window is done.
                    let tail = !over
                        && matches!(
                            self.frames.last(),
                            Some(Frame::Return { .. } | Frame::FinishList { .. })
                        );
                    if tail {
                        self.slots.truncate(self.base);
                    } else {
                        self.push_frame(Frame::Return { def: self.def, base: self.base })?;
                        self.base = self.slots.len();
                    }
                    self.def = def;
                    self.slots.resize(self.base + self.body().vars.len(), Value::Int(0));
                    let captures = self.captures(def, lam);
                    for (&v, &x) in captures.iter().zip(self.heap.values(env)) {
                        self.slots[self.base + v.0 as usize] = x;
                    }
                    let Expr::Lam { params, body } = self.body().exprs[lam] else {
                        unreachable!("a lambda")
                    };
                    for (k, p) in self.body().ids(params).enumerate() {
                        self.slots[self.base + p.0 as usize] = self.operands[base + k];
                    }
                    self.operands.drain(base..base + arity);
                    Ok(Step::Eval(body))
                }
            };
        }
    }

    /// Binds a recursive group's closures, each seeing all of them.
    fn letrec(&mut self, binds: Range<(VarId, ExprId)>) -> Result<(), Trap> {
        let body = self.body();
        let mut made = Vec::with_capacity(binds.len as usize / 2);
        for (v, lam) in body.pairs(binds) {
            let Step::Return(closure) = self.eval(lam)? else {
                unreachable!("a lambda is a value")
            };
            self.slots[self.base + v.0 as usize] = closure;
            made.push((v, lam, closure));
        }
        for &(_, lam, closure) in &made {
            let captures = self.captures(self.def, lam);
            for &(v, _, other) in &made {
                if let Some(k) = captures.iter().position(|&c| c == v) {
                    self.heap.set_env(closure, k, other);
                }
            }
        }
        Ok(())
    }

    /// The variables lambda `lam` of `def` uses but does not bind, in [`VarId`] order.
    fn captures(&mut self, def: DefId, lam: ExprId) -> Rc<[VarId]> {
        let body = &self.core.defs[def].body;
        self.captures.entry((def, lam)).or_insert_with(|| body.free_vars(lam).into()).clone()
    }

    /// The first arm `v` passes.
    fn select(&self, v: Value, arms: &[Arm]) -> ExprId {
        let passes = |test: Test| match test {
            Test::Tag(t) => self.heap.tag(v) == t,
            Test::Int(n) => v == Value::Int(n),
            Test::Char(c) => v == Value::Char(c),
            Test::Str(s) => self.heap.str(v) == self.core.strings.get(s),
            Test::Default => true,
        };
        arms.iter().find(|a| passes(a.test)).expect("a checked switch covers its scrutinee").body
    }

    fn string(&mut self, s: StrId) -> Result<Value, Trap> {
        if let Some(v) = self.strings[s] {
            return Ok(v);
        }
        let v = self.heap.string(self.core.strings.get(s))?;
        self.strings[s] = Some(v);
        Ok(v)
    }

    fn primitive(&mut self, k: PrimitiveRef) -> Result<Value, Trap> {
        if let Some(v) = self.primitives[k] {
            return Ok(v);
        }
        let name = &self.core.primitives[k];
        let primitive = Primitive::named(name)
            .ok_or_else(|| Trap::Internal(format!("eval has no primitive `{name}`")))?;
        let v = self.function(primitive)?;
        self.primitives[k] = Some(v);
        Ok(v)
    }

    /// `primitive` as a function value.
    fn function(&mut self, primitive: Primitive) -> Result<Value, Trap> {
        if let Some(&v) = self.functions.get(&primitive) {
            return Ok(v);
        }
        let v = self.heap.closure(Code::Primitive(primitive), primitive.arity(), &[])?;
        self.functions.insert(primitive, v);
        Ok(v)
    }
}

/// Child `k` of a node whose children are operands, if it has one.
fn child(body: &Body, node: ExprId, k: usize) -> Option<ExprId> {
    let (first, args) = match body.exprs[node] {
        Expr::App { func, args } => (Some(func), args),
        Expr::Con { args, .. } | Expr::Record { args } | Expr::Jump { args, .. } => (None, args),
        Expr::Update { fields, .. } => return body.pairs(fields).nth(k).map(|(_, value)| value),
        _ => unreachable!("only constructors, records, updates, calls and jumps have operands"),
    };
    let k = match first {
        Some(f) if k == 0 => return Some(f),
        Some(_) => k - 1,
        None => k,
    };
    (k < args.len as usize).then(|| body.at(args, k))
}

#[cfg(test)]
mod tests {
    use elmx_base::Range;

    use super::*;
    use crate::fixture::{Fixture, node};
    use crate::ir::Arm;

    /// A chain of list producers changes definitions on every call. The
    /// suspended cons needs its own code, but no second frame for a return.
    #[test]
    fn a_pending_cons_keeps_its_head_and_uses_one_frame() {
        let mut f = Fixture::new();
        let list = f.list(f.int);
        let fun = f.arrow(f.int, list);
        let mut previous = None;
        for i in 0..20 {
            previous = Some(f.def(fun, |b, f| {
                let x = b.var(f.name, f.int, &[]);
                let head = node(b, Expr::Local(x, Range::default()), f.int);
                let tail = match previous {
                    None => node(b, Expr::Con { tag: crate::NIL, args: Range::default() }, list),
                    Some(d) => {
                        let func = node(b, Expr::Global(d, Range::default()), fun);
                        let n = node(b, Expr::Int(i), f.int);
                        let args = b.list([n.0]);
                        node(b, Expr::App { func, args }, list)
                    }
                };
                let args = b.list([head.0, tail.0]);
                let body = node(b, Expr::Con { tag: crate::CONS, args }, list);
                let params = b.list([x.0]);
                node(b, Expr::Lam { params, body }, fun)
            }));
        }
        let entry = f.def(list, |b, f| {
            let func = node(b, Expr::Global(previous.unwrap(), Range::default()), fun);
            let n = node(b, Expr::Int(20), f.int);
            let args = b.list([n.0]);
            node(b, Expr::App { func, args }, list)
        });
        assert_eq!(crate::check(&f.core), Ok(()));
        let mut machine = Machine::new(&f.core, Limits { depth: 24, ..Limits::default() });
        for d in reach(&f.core, &[entry]).order {
            machine.globals[d] = Some(machine.global(d).unwrap());
        }
        let actual = machine.heap.items(machine.globals[entry].unwrap());
        assert_eq!(actual, (1..=20).rev().map(Value::Int).collect::<Vec<_>>());
    }

    /// `main = case True of False -> "unreachable"`, a `case` the frontend would reject but a
    /// trusted dependency may hold: its decision tree's missing branch is a [`Expr::Fail`].
    #[test]
    fn a_decision_no_arm_takes_is_the_incomplete_match_trap() {
        let mut f = Fixture::new();
        let s = f.core.strings.push(b"unreachable");
        let main = f.def(f.string, |b, f| {
            let on = b.var(f.name, f.bool, &[]);
            let t = node(b, Expr::Con { tag: 0, args: Range::default() }, f.bool);
            let text = node(b, Expr::Str(s), f.string);
            let fail = node(b, Expr::Fail, f.string);
            let arms = b.arm_list([
                Arm { test: Test::Tag(1), body: text },
                Arm { test: Test::Default, body: fail },
            ]);
            let switch = node(b, Expr::Switch { on, arms }, f.string);
            node(b, Expr::Let { var: on, value: t, body: switch }, f.string)
        });
        assert_eq!(crate::check(&f.core), Ok(()));
        let outcome = eval(&f.core, main);
        assert_eq!((outcome.output, outcome.trap), (Vec::new(), Some(Trap::IncompleteMatch)));
    }
}
