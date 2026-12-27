//! The Core interpreter: an abstract machine with an explicit continuation stack (a CEK
//! machine: Felleisen and Friedman, "Control operators, the SECD-machine, and the
//! λ-calculus", 1986), so a deep program meets the depth limit, never the Rust stack's.
//!
//! It runs any Core, lowered or monomorphic, in nuni's evaluation order: the top-level values the
//! entry reaches, each once, in [`crate::reach`]'s order; in a call the function, then the
//! arguments left to right; a `let`'s value before its body. Primitives come from its own
//! table ([`primitive`]). A closure holds the values of the variables its lambda uses but does
//! not bind; a call to it runs in a window of the value stack with a slot per variable of its
//! body, those captures written in. A call in tail position replaces its caller's window, so
//! loops run in constant depth. A join point needs no frame: jumps are in tail position, so a jump continues
//! where its join point would return. Values live in an arena ([`heap`]) dropped with the run.
//!
//! The machine passes types where the program's classes need them: it runs each body under a
//! substitution of closed types for its quantifiers, which a closure keeps. A method's use
//! resolves, at its instantiation closed under the substitution, through [`Core::resolve`]; a
//! definition with a context is evaluated once per closed instantiation it is used at, when first
//! used; and a `let` group with one once per closed instantiation of its uses, in
//! monomorphization's order ([`copies`]), its variable holding the copies. Instances' and classes'
//! definitions of methods are evaluated when first resolved to, not in [`crate::reach`]'s order.
//!
//! Traps end the run ([`Trap`]): the program's own, three resource limits ([`Limits`]), and
//! [`Trap::Internal`] for code this interpreter cannot run (a primitive missing from its table).

mod copies;
mod heap;
mod primitive;

use std::cmp::Ordering;
use std::rc::Rc;

use nuni_base::IndexVec;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{Range, Symbol};

use crate::class::{Base, Head};
use crate::ir::{Arm, Body, Core, DefId, Expr, ExprId, PrimitiveRef, StrId, Test, VarId};
use crate::lower::{EQ, FALSE, GT, LT, TRUE};
use crate::reach::evaluated;
use crate::trap::{Outcome, Trap};
use crate::types::{Type, TypeId, Types, UnionId};
use copies::{Key, Scope};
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

/// Runs the program whose `main` is the first of `roots`, a `String`: evaluates what they reach, in
/// [`crate::evaluated`]'s order, and prints its value and a newline. The program must reach nothing
/// [`crate::reach`] reports.
///
/// Before monomorphization a value is evaluated once for all types it is used at, and one with a context where it is first used,
/// so what it logs may differ from the program's (`eval.top`); no run compares that.
pub fn eval(core: &Core, roots: &[DefId]) -> Outcome {
    eval_with(core, roots, Limits::default())
}

/// [`eval`] within `limits`.
pub fn eval_with(core: &Core, roots: &[DefId], limits: Limits) -> Outcome {
    let mut m = Machine::new(core, limits);
    let mut by_resolution: IndexVec<DefId, bool> = core.defs.iter().map(|_| false).collect();
    for d in core.method_definitions() {
        by_resolution[d] = true;
    }
    for d in evaluated(core, roots).order {
        if core.defs[d].constrained || by_resolution[d] || m.globals[d].is_some() {
            continue;
        }
        m.started[d] = true;
        match m.global(d) {
            Ok(v) => m.globals[d] = Some(v),
            Err(trap) => return Outcome { output: Vec::new(), trap: Some(trap) },
        }
    }
    let main = m.globals[roots[0]].expect("the entry is evaluated");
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
    /// A call returns to `def`'s body, its window at `base`, under substitution `tenv`.
    Return { def: DefId, base: usize, tenv: u32 },
    /// An over-applied call returns a function, to be applied to the operands from `base`.
    Apply { base: usize },
    /// A top-level definition's value is being evaluated where it is first used.
    Store(Store),
    /// A comparison by the instances written for the parts of a type: the last pair's result
    /// is coming, and `rest` are the pairs after it, last first.
    Compare { by: Primitive, rest: Vec<(TypeId, Value, Value)> },
    /// The function that compares the operands from `base` is being evaluated.
    With { base: usize },
    /// Copy `k` of the copies `list` of constrained `let` `node` is being evaluated, the
    /// copies before it on the operand stack from `base`; the `let` is under `tenv`.
    Copy { node: ExprId, list: u32, k: usize, base: usize, tenv: u32 },
}

/// Where a definition's value evaluated at its first use is kept.
enum Store {
    /// A definition without a context.
    Global(DefId),
    /// A definition with a context, at a closed instantiation.
    Instance(DefId, Key),
}

/// The copies of a constrained `let` group: its quantifiers, and the key of each copy, in
/// order. A member's variable holds a constructor whose tag names its copies, its fields the
/// member's value in each copy.
struct Copies {
    quant: Vec<TypeId>,
    keys: Rc<[Key]>,
}

struct Machine<'c> {
    core: &'c Core,
    heap: Heap<'c>,
    globals: IndexVec<DefId, Option<Value>>,
    /// The definitions whose evaluation has begun.
    started: IndexVec<DefId, bool>,
    /// Each string literal's value, made once.
    strings: IndexVec<StrId, Option<Value>>,
    /// Each primitive's function value, made once.
    primitives: IndexVec<PrimitiveRef, Option<Value>>,
    /// Each of the table's functions as a value, made once.
    functions: HashMap<Primitive, Value>,
    /// Each lambda's captured variables, found once.
    captures: HashMap<(DefId, ExprId), Rc<[VarId]>>,
    /// The program's types, extended with the closed types the run needs.
    types: Types,
    /// Every substitution met, the empty one first, and each one's ID.
    tenvs: Vec<Scope>,
    tenv_ids: HashMap<Vec<(TypeId, TypeId)>, u32>,
    /// Whether comparing a type's values can meet a written instance.
    by_instances: HashMap<(Base, TypeId), bool>,
    /// The values of definitions with a context, by closed instantiation.
    instances: HashMap<(DefId, Key), Value>,
    /// Every constrained `let` group's copies met, and their ID by group and substitution.
    copies: Vec<Copies>,
    copies_ids: HashMap<(DefId, ExprId, u32), u32>,
    /// The value stack: one window per active call.
    slots: Vec<Value>,
    frames: Vec<Frame>,
    operands: Vec<Value>,
    /// The definition whose body runs, its window, and its substitution.
    def: DefId,
    base: usize,
    tenv: u32,
    fuel: u64,
    depth: usize,
}

impl<'c> Machine<'c> {
    fn new(core: &'c Core, limits: Limits) -> Self {
        Machine {
            core,
            heap: Heap::new(core, limits.memory),
            globals: core.defs.iter().map(|_| None).collect(),
            started: core.defs.iter().map(|_| false).collect(),
            strings: (0..core.strings.len()).map(|_| None).collect(),
            primitives: core.primitives.iter().map(|_| None).collect(),
            functions: HashMap::default(),
            captures: HashMap::default(),
            types: core.types.clone(),
            tenvs: vec![Scope::new(Vec::new())],
            tenv_ids: HashMap::from_iter([(Vec::new(), 0)]),
            by_instances: HashMap::default(),
            instances: HashMap::default(),
            copies: Vec::new(),
            copies_ids: HashMap::default(),
            slots: Vec::new(),
            frames: Vec::new(),
            operands: Vec::new(),
            def: DefId(0),
            base: 0,
            tenv: 0,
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
        self.tenv = 0;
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
            Expr::Local(v, inst) if body.vars[v].constrained => self.copy_of(v, inst),
            Expr::Local(v, _) => self.slot(v),
            Expr::Global(d, inst) => return self.global_use(d, inst),
            Expr::Method(m, inst) => {
                let inst: Vec<TypeId> = body.ids(inst).map(|t| self.close(t)).collect();
                let found = self.core.resolve(&self.types, m, &inst);
                let base = match &found {
                    Some((d, _)) => self.core.alias(*d)
                        .and_then(|k| Base::of_primitive(&self.core.primitives[k])),
                    None => self.core.structural(m),
                };
                if let Some(base) = base {
                    return Ok(Step::Return(self.comparison(base.primitive(), inst[0])?));
                }
                let Some((d, inst)) = found else {
                    let name = self.core.methods[m].name;
                    return Err(Trap::Internal(format!("no instance for method {name:?}")));
                };
                return self.value_at(d, inst.into());
            }
            Expr::Primitive(k) => {
                let name = &self.core.primitives[k];
                match self.core.types[body.types[e]] {
                    Type::Fn([of, _]) if ["Dict.hash", "Dict.isHashed"].contains(&name.as_str()) => {
                        let of = self.close(of);
                        self.heap.closure(Code::Key { hash: name == "Dict.hash", of }, 1, &[])?
                    }
                    Type::Fn([of, _]) if Base::of_primitive(name).is_some() => {
                        let of = self.close(of);
                        self.comparison(name, of)?
                    }
                    _ => self.primitive(k)?,
                }
            }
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
                let code = Code::Lam { def: self.def, lam: e, tenv: self.tenv };
                self.heap.closure(code, params.len, &env)?
            }
            Expr::Let { var, .. } if body.vars[var].constrained => return self.copies(e),
            Expr::LetRec { binds, .. }
                if body.pairs(binds).any(|(v, _)| body.vars[v].constrained) =>
            {
                return self.copies(e);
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
            Frame::Return { def, base, tenv } => {
                self.slots.truncate(self.base);
                self.def = def;
                self.base = base;
                self.tenv = tenv;
                Ok(Step::Return(v))
            }
            Frame::Apply { base } | Frame::With { base } => self.apply(v, base),
            Frame::Compare { by, rest } => {
                let same = match by.base() {
                    Base::Equal => TRUE,
                    Base::Order => EQ,
                };
                if self.heap.tag(v) == same { self.compare(by, rest) } else { self.compared(by, v) }
            }
            Frame::Store(Store::Global(d)) => {
                self.globals[d] = Some(v);
                Ok(Step::Return(v))
            }
            Frame::Store(Store::Instance(d, key)) => {
                self.instances.insert((d, key), v);
                Ok(Step::Return(v))
            }
            Frame::Copy { node, list, k, base, tenv } => {
                self.operands.push(v);
                let Expr::Let { var, value, body } = self.body().exprs[node] else {
                    unreachable!("a let")
                };
                if k + 1 < self.copies[list as usize].keys.len() {
                    self.tenv = self.copy_tenv(tenv, list, k + 1);
                    self.frames.push(Frame::Copy { node, list, k: k + 1, base, tenv });
                    return Ok(Step::Eval(value));
                }
                self.tenv = tenv;
                let copies = self.heap.con(UnionId::LIST, list, &self.operands[base..])?;
                self.operands.truncate(base);
                self.slots[self.base + var.0 as usize] = copies;
                Ok(Step::Eval(body))
            }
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
                Obj::Con { .. } | Obj::Record { .. } | Obj::Str(_) => {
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
                Code::Compare { by, of } => {
                    let (x, y) = (self.operands[base], self.operands[base + 1]);
                    self.operands.drain(base..base + arity);
                    self.compare(by, vec![(of, x, y)])
                }
                Code::Key { hash, of } => {
                    let key = self.operands[base];
                    self.operands.drain(base..base + arity);
                    let hashed = self.core.hashed(&self.types, of);
                    Ok(Step::Return(if hash {
                        Value::Int(if hashed { self.hash(of, key) } else { 0 })
                    } else {
                        Value::Imm(self.core.known.bool.expect("Bool"), if hashed { TRUE } else { FALSE })
                    }))
                }
                Code::Lam { def, lam, tenv } => {
                    // A call whose value is its caller's: the caller's window is done.
                    let tail = !over
                        && matches!(
                            self.frames.last(),
                            Some(Frame::Return { .. } | Frame::FinishList { .. })
                        );
                    if tail {
                        self.slots.truncate(self.base);
                    } else {
                        let caller =
                            Frame::Return { def: self.def, base: self.base, tenv: self.tenv };
                        self.push_frame(caller)?;
                        self.base = self.slots.len();
                    }
                    self.def = def;
                    self.tenv = tenv;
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

    /// `t` closed under the running body's substitution.
    fn close(&mut self, t: TypeId) -> TypeId {
        self.types.close(t, &mut self.tenvs[self.tenv as usize].memo)
    }

    /// The ID of substitution `pairs`.
    fn tenv_of(&mut self, pairs: Vec<(TypeId, TypeId)>) -> u32 {
        if let Some(&t) = self.tenv_ids.get(&pairs) {
            return t;
        }
        let t = self.tenvs.len() as u32;
        self.tenv_ids.insert(pairs.clone(), t);
        self.tenvs.push(Scope::new(pairs));
        t
    }

    /// A use of top-level definition `d` at `inst` (none: at its own type).
    fn global_use(&mut self, d: DefId, inst: Range<TypeId>) -> Result<Step, Trap> {
        let def = &self.core.defs[d];
        if !def.constrained {
            return self.value_at(d, Key::default());
        }
        let key = if inst.len == 0 {
            def.quant.iter().map(|&q| self.close(q)).collect()
        } else {
            let inst: Vec<TypeId> = self.body().ids(inst).collect();
            inst.into_iter().map(|t| self.close(t)).collect()
        };
        self.value_at(d, key)
    }

    /// Definition `d`'s value at closed instantiation `key` (ignored if it has no context),
    /// evaluated now if it is the first use.
    fn value_at(&mut self, d: DefId, key: Key) -> Result<Step, Trap> {
        let def = &self.core.defs[d];
        let (store, tenv) = if def.constrained {
            if let Some(&v) = self.instances.get(&(d, key.clone())) {
                return Ok(Step::Return(v));
            }
            let pairs = def.quant.iter().copied().zip(key.iter().copied()).collect();
            (Store::Instance(d, key), self.tenv_of(pairs))
        } else {
            if let Some(v) = self.globals[d] {
                return Ok(Step::Return(v));
            }
            // Its own value needs it.
            if std::mem::replace(&mut self.started[d], true) {
                return Err(Trap::Stack);
            }
            (Store::Global(d), 0)
        };
        self.push_frame(Frame::Return { def: self.def, base: self.base, tenv: self.tenv })?;
        self.push_frame(Frame::Store(store))?;
        self.def = d;
        self.base = self.slots.len();
        self.tenv = tenv;
        self.slots.resize(self.base + self.body().vars.len(), Value::Int(0));
        Ok(Step::Eval(self.body().root))
    }

    /// The copies of constrained `let` group `node` under the running substitution.
    fn copies_of(&mut self, node: ExprId) -> u32 {
        let at = (self.def, node, self.tenv);
        if let Some(&id) = self.copies_ids.get(&at) {
            return id;
        }
        let body = &self.core.defs[self.def].body;
        let quant = copies::group(body, node).expect("a polymorphic group").quant;
        let scope = &self.tenvs[self.tenv as usize].pairs;
        let keys = copies::instantiations(body, &mut self.types, node, scope).into();
        let id = self.copies.len() as u32;
        self.copies.push(Copies { quant, keys });
        self.copies_ids.insert(at, id);
        id
    }

    /// The substitution of copy `k` of `list`, made under `tenv`.
    fn copy_tenv(&mut self, tenv: u32, list: u32, k: usize) -> u32 {
        let copies = &self.copies[list as usize];
        let mut pairs = self.tenvs[tenv as usize].pairs.clone();
        pairs.extend(copies.quant.iter().copied().zip(copies.keys[k].iter().copied()));
        self.tenv_of(pairs)
    }

    /// Binds constrained group `node`'s copies, then goes on to its body: a `let`'s values
    /// are evaluated copy by copy, a `letrec`'s closures are made, each copy's seeing the
    /// group's copies.
    fn copies(&mut self, node: ExprId) -> Result<Step, Trap> {
        let list = self.copies_of(node);
        let n = self.copies[list as usize].keys.len();
        let tenv = self.tenv;
        match self.body().exprs[node] {
            Expr::Let { body, .. } if n == 0 => Ok(Step::Eval(body)),
            Expr::Let { value, .. } => {
                let base = self.operands.len();
                self.tenv = self.copy_tenv(tenv, list, 0);
                self.push_frame(Frame::Copy { node, list, k: 0, base, tenv })?;
                Ok(Step::Eval(value))
            }
            Expr::LetRec { binds, body } => {
                let members: Vec<(VarId, ExprId)> = self.body().pairs(binds).collect();
                let mut made = Vec::with_capacity(n * members.len());
                for k in 0..n {
                    self.tenv = self.copy_tenv(tenv, list, k);
                    for &(_, lam) in &members {
                        let Step::Return(closure) = self.eval(lam)? else {
                            unreachable!("a lambda is a value")
                        };
                        made.push(closure);
                    }
                }
                self.tenv = tenv;
                let mut held = Vec::with_capacity(members.len());
                for (m, &(v, _)) in members.iter().enumerate() {
                    let each: Vec<Value> = (0..n).map(|k| made[k * members.len() + m]).collect();
                    let copies = self.heap.con(UnionId::LIST, list, &each)?;
                    self.slots[self.base + v.0 as usize] = copies;
                    held.push((v, copies));
                }
                for (i, &closure) in made.iter().enumerate() {
                    let captures = self.captures(self.def, members[i % members.len()].1);
                    for &(v, copies) in &held {
                        if let Some(k) = captures.iter().position(|&c| c == v) {
                            self.heap.set_env(closure, k, copies);
                        }
                    }
                }
                Ok(Step::Eval(body))
            }
            _ => unreachable!("a group is a binding"),
        }
    }

    /// The copy of constrained group member `v` a use at `inst` (none: at its own type) means.
    fn copy_of(&mut self, v: VarId, inst: Range<TypeId>) -> Value {
        let copies = self.slot(v);
        let list = self.heap.tag(copies) as usize;
        let body = &self.core.defs[self.def].body;
        let memo = &mut self.tenvs[self.tenv as usize].memo;
        let key = copies::key(body, &mut self.types, memo, &self.copies[list].quant, v, inst);
        let k = self.copies[list].keys.iter().position(|x| *x == key);
        self.heap.field(copies, k.expect("a use's copy exists") as u32)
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

    /// The hash of `key`, of type `of`: as the functions monomorphization makes.
    fn hash(&mut self, of: TypeId, key: Value) -> i64 {
        match key {
            Value::Int(n) => return crate::Prim::hash_int(n),
            Value::Char(c) => return crate::Prim::hash_int(i64::from(c)),
            Value::Float(x) => return crate::Prim::hash_float(f64::from_bits(x)),
            _ if self.types[of] == Type::String => return crate::Prim::hash(self.heap.str(key)),
            _ => {}
        }
        let mut hash = 0;
        let mut parts = vec![(of, key)];
        while let Some((of, v)) = parts.pop() {
            match &self.types[of] {
                Type::String => hash = crate::Prim::hash_mix(hash, crate::Prim::hash(self.heap.str(v))),
                Type::Record(names, fields) => {
                    let order = self.core.by_name(names);
                    parts.extend(order.iter().enumerate().rev().map(|(k, &f)| (fields[f], self.heap.part(v, k))));
                }
                Type::Union(u, args) => {
                    let (tag, union) = (self.heap.tag(v), &self.core.unions[*u]);
                    if union.ctors.len() > 1 {
                        hash = crate::Prim::hash_mix(hash, i64::from(tag));
                    }
                    let mut memo = union.params.iter().copied().zip(args.iter().copied()).collect();
                    let fields = union.ctors[tag as usize].clone();
                    for (k, &f) in fields.iter().enumerate().rev() {
                        parts.push((self.types.close(f, &mut memo), self.heap.part(v, k)));
                    }
                }
                _ => match v {
                    Value::Int(n) => hash = crate::Prim::hash_mix(hash, n),
                    Value::Char(c) => hash = crate::Prim::hash_mix(hash, i64::from(c)),
                    Value::Float(x) => hash = crate::Prim::hash_mix(hash, crate::Prim::hash_float(f64::from_bits(x))),
                    _ => unreachable!("a key with a hash"),
                },
            }
        }
        hash
    }

    /// Comparison primitive `name` on type `of`: on values as they are, unless a part of the
    /// type has an instance written for it.
    fn comparison(&mut self, name: &str, of: TypeId) -> Result<Value, Trap> {
        let by = Primitive::named(name)
            .ok_or_else(|| Trap::Internal(format!("eval has no primitive `{name}`")))?;
        if !self.by_instances(by.base(), of) {
            return self.function(by);
        }
        self.heap.closure(Code::Compare { by, of }, 2, &[])
    }

    /// Whether an instance written for `base` can be met comparing values of type `of`.
    fn by_instances(&mut self, base: Base, of: TypeId) -> bool {
        if let Some(&known) = self.by_instances.get(&(base, of)) {
            return known;
        }
        let mut stack = vec![of];
        let mut seen = HashSet::default();
        let mut found = false;
        while let Some(t) = stack.pop() {
            found = found
                || Head::of(&self.types[t]).is_some_and(|(h, _)| self.core.written(base, h).is_some());
            if !seen.insert(t) || found {
                continue;
            }
            match &self.types[t] {
                Type::Union(u, args) => {
                    stack.extend(args.iter());
                    stack.extend(self.core.unions[*u].ctors.iter().flatten());
                }
                Type::Record(_, fields) => stack.extend(fields.iter()),
                _ => {}
            }
        }
        self.by_instances.insert((base, of), found);
        found
    }

    /// Compares `pairs`, the last one first, each at its type: the first two parts that differ
    /// give the result.
    fn compare(&mut self, by: Primitive, mut pairs: Vec<(TypeId, Value, Value)>) -> Result<Step, Trap> {
        let base = by.base();
        while let Some((of, x, y)) = pairs.pop() {
            if let Some((head, args)) = Head::of(&self.types[of])
                && let Some(d) = self.core.written(base, head)
            {
                let key: Key = args.into();
                self.push_frame(Frame::Compare { by, rest: pairs })?;
                let at = self.operands.len();
                self.operands.extend([x, y]);
                self.push_frame(Frame::With { base: at })?;
                return self.value_at(d, key);
            }
            if !self.by_instances(base, of) {
                let all = Primitive::named(base.primitive()).expect("a comparison");
                let v = all.call(&mut self.heap, &[x, y])?;
                let same = match base {
                    Base::Equal => TRUE,
                    Base::Order => EQ,
                };
                if self.heap.tag(v) != same {
                    return self.compared(by, v);
                }
                continue;
            }
            let parts: Vec<TypeId> = match &self.types[of] {
                Type::Record(names, fields) => {
                    let order = self.core.by_name(names);
                    order.iter().map(|&k| fields[k]).collect::<Vec<_>>()
                }
                Type::Union(u, args) => {
                    let (a, b) = (self.heap.tag(x), self.heap.tag(y));
                    if a != b {
                        let v = self.heap.ordered(base, a.cmp(&b));
                        return self.compared(by, v);
                    }
                    let union = &self.core.unions[*u];
                    let mut memo =
                        union.params.iter().copied().zip(args.iter().copied()).collect();
                    let fields = union.ctors[a as usize].clone();
                    let fields = fields.iter().map(|&f| self.types.close(f, &mut memo));
                    fields.collect()
                }
                _ => unreachable!("only records and unions have parts"),
            };
            for (k, &t) in parts.iter().enumerate().rev() {
                pairs.push((t, self.heap.part(x, k), self.heap.part(y, k)));
            }
        }
        let v = self.heap.ordered(base, Ordering::Equal);
        self.compared(by, v)
    }

    /// The result of `by`, given its base comparison's result `v`.
    fn compared(&mut self, by: Primitive, v: Value) -> Result<Step, Trap> {
        let tag = self.heap.tag(v);
        let truth = match by {
            Primitive::NotEqual => tag != TRUE,
            Primitive::Lt => tag == LT,
            Primitive::Le => tag != GT,
            Primitive::Gt => tag == GT,
            Primitive::Ge => tag != LT,
            _ => return Ok(Step::Return(v)),
        };
        let bool = self.core.known.bool.expect("Bool");
        Ok(Step::Return(Value::Imm(bool, if truth { TRUE } else { FALSE })))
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
    use nuni_base::Range;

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
        for d in crate::reach(&f.core, &[entry]).order {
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
        let outcome = eval(&f.core, &[main]);
        assert_eq!((outcome.output, outcome.trap), (Vec::new(), Some(Trap::IncompleteMatch)));
    }
}
