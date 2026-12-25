//! Higher-order functions made first-order: each function called with a function it knows is
//! copied for it, so `List.foldl (\x n -> n + x) 0` is a loop with the addition in it and no
//! closure.
//!
//! First every local function becomes a definition taking the variables it captures before its
//! arguments (lambda lifting: Johnsson, "Lambda Lifting: Transforming Programs to Recursive
//! Equations", FPCA 1985), so a function value is always a definition or a primitive applied
//! to too few arguments; and a definition whose body is such a value takes the missing
//! arguments itself. Then the program is copied from its roots, a definition once per *shape*
//! of its arguments: for an argument that is a known function, which one, and the shapes of
//! what it holds. The copy takes the held values in the function's place. This is constructor
//! specialization (Peyton Jones, "Call-pattern Specialisation for Haskell Programs", ICFP
//! 2007) for function values, as defunctionalization finds them (Reynolds 1972). A recursive
//! function passing its function on calls its own copy.
//!
//! A function wrapping its argument in another at each call has no end of shapes: past a depth
//! ([`DEPTH`]) or a size ([`GROWTH`]) an argument is passed as a closure, and so is what a
//! function holds past [`WIDTH`] functions: `join f f` of `f = join g g` and so on doubles its
//! shape each time.
//!
//! Evaluation is as before: a function value has no effect, and what it holds is evaluated
//! where it was.

use std::rc::Rc;

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ByteRange, IndexVec, NO_NAME, Symbol};
use nuni_core::{Core, DefId, Prim, Shapes, Type, TypeId, UnionId};

use crate::term::{Function, Kind, Label, Program, Term, Var, deep};

/// How deep the functions in a shape nest.
const DEPTH: usize = 8;
/// How many functions a function of a shape may be, with those it holds.
const WIDTH: usize = 16;
/// How many times its size the program may grow, and the size it always may reach.
const GROWTH: usize = 16;
const ANY_SIZE: usize = 1 << 18;
/// How many copies a definition may have for functions that hold others, one that calls itself
/// and any other. A task's continuation holds the ones after it, so each use of a task would be
/// another shape of all that it is made of. Past this only the outer function is known. A loop
/// gains from its copy at each turn, what runs once does not.
const LOOPS: usize = 64;
const COPIES: usize = 8;

/// `core`, a monomorphic program, and `roots` in it, with known functions specialized.
pub fn specialize(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let mut program = lift(Program::new(core));
        expand(&mut program);
        let (program, roots) = Specializer::run(program, roots, core.defs.len());
        (program.core(), roots)
    })
}

/// The program with every local function a definition.
fn lift(mut program: Program) -> Program {
    for d in 0..program.defs.len() as u32 {
        let d = DefId(d);
        let mut lifter = Lifter { d, program: &mut program };
        let mut body = std::mem::replace(&mut lifter.program.defs[d].body, nothing());
        lifter.lift(&mut body);
        program.defs[d].body = body;
    }
    program
}

/// A place for a term taken out.
fn nothing() -> Term {
    Term::new(Kind::Fail, TypeId(0), ByteRange::default())
}

struct Lifter<'p> {
    /// The definition whose code it is.
    d: DefId,
    program: &'p mut Program,
}

impl Lifter<'_> {
    fn lift(&mut self, t: &mut Term) {
        match &mut t.kind {
            Kind::Lam(params, body) => {
                let (mut params, mut body) = (std::mem::take(params), std::mem::replace(&mut **body, nothing()));
                while let Kind::Lam(more, inner) = body.kind {
                    params.extend(more);
                    body = *inner;
                }
                self.lift(&mut body);
                let name = self.program.defs[self.d].site.name;
                let mut held = body.free_vars();
                held.retain(|v| !params.contains(v));
                let d = self.define(name, held.iter().copied().chain(params).collect(), body);
                *t = self.partial(d, &held, t.ty, t.span);
            }
            Kind::LetRec(binds, body) => {
                let mut binds = std::mem::take(binds);
                let mut body = std::mem::replace(&mut **body, nothing());
                self.lift(&mut body);
                for (_, value) in &mut binds {
                    let Kind::Lam(_, code) = &mut value.kind else {
                        unreachable!("a recursive group binds lambdas")
                    };
                    self.lift(code);
                }
                let mut held: Vec<Var> = binds.iter().flat_map(|(_, f)| f.free_vars()).collect();
                let mut seen: Vec<Var> = binds.iter().map(|&(v, _)| v).collect();
                held.retain(|v| !seen.contains(v) && { seen.push(*v); true });
                // Every member takes what the group holds, under names of its own.
                let ids: HashMap<Var, DefId> = (binds.iter().zip(self.program.defs.len() as u32..))
                    .map(|(&(v, _), d)| (v, DefId(d)))
                    .collect();
                self.resolve(&mut body, &ids, &held);
                for (v, value) in binds {
                    let Kind::Lam(params, code) = value.kind else { unreachable!("checked") };
                    let mut code = *code;
                    self.resolve(&mut code, &ids, &held);
                    let name = self.program.vars[v.0 as usize].0;
                    self.define(name, held.iter().copied().chain(params).collect(), code);
                }
                *t = body;
            }
            _ => t.each_child_mut(|x| self.lift(x)),
        }
    }

    /// The definition named `name` of function `params -> body`, its variables other than those
    /// of the code it leaves.
    fn define(&mut self, name: Symbol, params: Vec<Var>, body: Term) -> DefId {
        let of = &self.program.defs[self.d];
        let site = nuni_core::Site { name, span: body.span, ..of.site };
        let rank = of.rank;
        self.program.defs.push(Function { site, rank, params, body })
    }

    /// Definition `d` applied to the variables it captures.
    fn partial(&mut self, d: DefId, held: &[Var], ty: TypeId, span: ByteRange) -> Term {
        if held.is_empty() {
            return Term::new(Kind::Global(d), ty, span);
        }
        let f = Term::new(Kind::Global(d), self.program.function_type(held, ty), span);
        let args = held.iter().map(|&v| Term::new(Kind::Var(v), self.program.type_of(v), span));
        Term::new(Kind::App(Box::new(f), args.collect()), ty, span)
    }

    /// Replaces the members of a recursive group in `t` by their definitions `ids`.
    fn resolve(&mut self, t: &mut Term, ids: &HashMap<Var, DefId>, held: &[Var]) {
        if let Kind::Var(v) = t.kind {
            if let Some(&d) = ids.get(&v) {
                *t = self.partial(d, held, t.ty, t.span);
            }
            return;
        }
        t.each_child_mut(|x| self.resolve(x, ids, held));
    }
}

/// Gives each definition whose body is a function applied to too few arguments the missing
/// parameters, until none is left. What such a body holds must cost nothing to make again, as
/// it is made at each call.
fn expand(program: &mut Program) {
    let mut again = true;
    while again {
        again = false;
        for d in 0..program.defs.len() as u32 {
            let d = DefId(d);
            let Some(missing) = missing(program, &program.defs[d].body) else { continue };
            let body = std::mem::replace(&mut program.defs[d].body, nothing());
            let (name, span) = (program.defs[d].site.name, body.span);
            let (types, result) = parameters(&program.core, body.ty, missing);
            let params: Vec<Var> = types.into_iter().map(|t| program.var(name, t)).collect();
            let args = params.iter().map(|&p| Term::new(Kind::Var(p), program.type_of(p), span));
            let args: Vec<Term> = args.collect();
            program.defs[d].body = apply(body, args, result, span);
            program.defs[d].params.extend(params);
            again = true;
        }
    }
}

/// How many arguments `t` lacks, if it is a known function applied to too few, all free to
/// make again.
fn missing(program: &Program, t: &Term) -> Option<usize> {
    let (f, args) = match &t.kind {
        Kind::App(f, args) => (&**f, &args[..]),
        _ => (t, &[][..]),
    };
    let arity = arity(program, f)?;
    let free = |x: &Term| x.is_atom() || missing(program, x).is_some();
    (args.len() < arity && args.iter().all(free)).then(|| arity - args.len())
}

/// How many arguments the function `f` names takes, if it names one.
fn arity(program: &Program, f: &Term) -> Option<usize> {
    let n = match f.kind {
        Kind::Global(d) => program.defs[d].params.len(),
        Kind::Prim(p) => p.info().params.len(),
        _ => 0,
    };
    (n > 0).then_some(n)
}

/// The types of the first `n` parameters of a function of type `ty`, and what is left.
fn parameters(core: &Core, mut ty: TypeId, n: usize) -> (Vec<TypeId>, TypeId) {
    let mut params = Vec::with_capacity(n);
    for _ in 0..n {
        let Type::Fn([a, r]) = core.types[ty] else { unreachable!("a function's type") };
        params.push(a);
        ty = r;
    }
    (params, ty)
}

/// `f` applied to `args`, one application if `f` is one, which must lack them all.
fn apply(f: Term, args: Vec<Term>, ty: TypeId, span: ByteRange) -> Term {
    if args.is_empty() {
        return f;
    }
    let (f, args) = match f.kind {
        Kind::App(g, mut first) => {
            first.extend(args);
            (g, first)
        }
        _ => (Box::new(f), args),
    };
    Term::new(Kind::App(f, args), ty, span)
}

/// A function known at compile time.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Head {
    /// A definition of the program copied.
    Def(DefId),
    Prim(Prim),
}

/// What is known of an argument.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Shape {
    /// Its type.
    Any(TypeId),
    /// The function, holding arguments of these shapes, fewer than it takes.
    Fn(Head, Rc<[Shape]>, TypeId),
}

/// A known function and what it holds.
#[derive(Clone, Debug)]
struct Known {
    head: Head,
    held: Vec<Held>,
    ty: TypeId,
}

/// An argument a known function holds, or is given.
#[derive(Clone, Debug)]
enum Held {
    /// Its value; in a [`Known`] kept for later, an atom.
    Any(Term),
    Fn(Known),
}

impl Held {
    fn shape(&self) -> Shape {
        match self {
            Held::Any(t) => Shape::Any(t.ty),
            Held::Fn(k) => Shape::Fn(k.head, k.held.iter().map(Held::shape).collect(), k.ty),
        }
    }

    /// How many functions it is, with those it holds.
    fn width(&self) -> usize {
        match self {
            Held::Any(_) => 0,
            Held::Fn(k) => 1 + k.held.iter().map(Held::width).sum::<usize>(),
        }
    }

    /// Moves the values it holds, in order, to `out`.
    fn values(self, out: &mut Vec<Term>) {
        match self {
            Held::Any(t) => out.push(t),
            Held::Fn(k) => k.held.into_iter().for_each(|h| h.values(out)),
        }
    }

    fn depth(&self) -> usize {
        match self {
            Held::Any(_) => 0,
            Held::Fn(k) => 1 + k.held.iter().map(Held::depth).max().unwrap_or(0),
        }
    }
}

/// What a variable of the program copied is in the copy.
#[derive(Clone, Debug)]
enum Binding {
    Var(Var),
    Fn(Known),
}

struct Specializer {
    /// A lifted function inherits the rank of its enclosing definition.
    original_defs: usize,
    sort_by_rank: Option<u32>,
    /// The program copied: its definitions are read, its variables and types added to.
    from: Program,
    defs: IndexVec<DefId, Option<Function>>,
    /// The copy of each definition for each shape of its arguments.
    copies: HashMap<(DefId, Rc<[Shape]>), DefId>,
    queue: Vec<(DefId, DefId, Rc<[Shape]>)>,
    env: HashMap<Var, Binding>,
    /// How many more copies a definition may have for functions that hold functions.
    nested: HashMap<DefId, usize>,
    labels: HashMap<Label, Label>,
    /// The size of the copies made, and the size past which nothing more is specialized.
    size: usize,
    limit: usize,
}

impl Specializer {
    fn run(mut from: Program, roots: &[DefId], original_defs: usize) -> (Program, Vec<DefId>) {
        let size: usize = from.defs.iter().map(|f| f.body.size()).sum();
        let mut s = Specializer {
            original_defs,
            sort_by_rank: from.core.known.list_sort_by_rank.take(),
            from,
            defs: IndexVec::new(),
            copies: HashMap::default(),
            queue: Vec::new(),
            env: HashMap::default(),
            nested: HashMap::default(),
            labels: HashMap::default(),
            size: 0,
            limit: size * GROWTH + ANY_SIZE,
        };
        let roots = roots.iter().map(|&r| s.generic(r)).collect();
        while let Some((to, d, shapes)) = s.queue.pop() {
            let copy = s.copy_of(d, &shapes);
            s.size += copy.body.size();
            s.defs[to] = Some(copy);
        }
        let copies = s.defs.iter_mut().map(|f| f.take().expect("every copy was made"));
        let defs = copies.collect();
        (Program { defs, ..s.from }, roots)
    }

    /// The copy of `d` for arguments of `shapes`.
    fn demand(&mut self, d: DefId, shapes: Rc<[Shape]>) -> DefId {
        if let Some(&copy) = self.copies.get(&(d, Rc::clone(&shapes))) {
            return copy;
        }
        let copy = self.defs.push(None);
        self.copies.insert((d, Rc::clone(&shapes)), copy);
        self.queue.push((copy, d, shapes));
        copy
    }

    /// The copy of `d` for arguments nothing is known of.
    fn generic(&mut self, d: DefId) -> DefId {
        let params = &self.from.defs[d].params;
        let shapes = params.iter().map(|&p| Shape::Any(self.from.type_of(p))).collect();
        self.demand(d, shapes)
    }

    fn copy_of(&mut self, d: DefId, shapes: &[Shape]) -> Function {
        self.env.clear();
        self.labels.clear();
        let source = &self.from.defs[d];
        let (site, rank, params) = (source.site, source.rank, source.params.clone());
        let span = source.body.span;
        let mut copied = Vec::new();
        for (&p, shape) in params.iter().zip(shapes) {
            let name = self.from.vars[p.0 as usize].0;
            let binding = match self.parameter(name, shape, &mut copied) {
                Held::Any(Term { kind: Kind::Var(v), .. }) => Binding::Var(v),
                Held::Any(_) => unreachable!("a parameter is a variable"),
                Held::Fn(k) => Binding::Fn(k),
            };
            self.env.insert(p, binding);
        }
        if copied.is_empty() && !params.is_empty() {
            let int = self.int();
            copied.push(self.from.var(site.name, int));
        }
        if (d.0 as usize) < self.original_defs && self.sort_by_rank == Some(rank)
            && let Some(body) = self.sort_int(shapes, &copied, span)
        {
            return Function { site, rank, params: copied, body };
        }
        let source = std::mem::replace(&mut self.from.defs[d].body, nothing());
        let body = self.copy(&source);
        self.from.defs[d].body = source;
        Function { site, rank, params: copied, body }
    }

    /// Only a projection of an Int can be replaced by reading a slot directly.
    fn sort_int(&mut self, shapes: &[Shape], params: &[Var], span: ByteRange) -> Option<Term> {
        let [Shape::Fn(Head::Def(key), held, _), Shape::Any(list)] = shapes else { return None };
        let &[xs] = params else { return None };
        let key = &self.from.defs[*key];
        let &[param] = key.params.as_slice() else { return None };
        let core = &self.from.core;
        let Type::Union(UnionId::LIST, args) = &core.types[*list] else { return None };
        let elem = args[0];
        if !held.is_empty() || self.from.type_of(param) != elem || core.types[key.body.ty] != Type::Int {
            return None;
        }
        let (slot, rank) = match key.body.kind {
            Kind::Var(v) if v == param && core.types[elem] == Type::Int => (0, -1),
            Kind::Access { of, field } if of == param => {
                let Type::Record(names, types) = &core.types[elem] else { return None };
                let index = names.iter().position(|&name| name == field)?;
                if core.types[types[index]] != Type::Int {
                    return None;
                }
                let mut layouts = Shapes::new(core);
                let flat = layouts.flat(elem)?;
                let part = flat.ctors[0][index][0];
                let slot = layouts.cell(*list).fields[0][part];
                (i64::from(slot), i64::from(core.field_ranks[&field]))
            }
            _ => return None,
        };
        let int = key.body.ty;
        let args = vec![
            Term::new(Kind::Var(xs), *list, span),
            Term::new(Kind::Int(slot), int, span),
            Term::new(Kind::Int(rank), int, span),
        ];
        let ty = self.from.core.types.arrows(&[*list, int, int], *list);
        let prim = Term::new(Kind::Prim(Prim::ListSortInt), ty, span);
        Some(Term::new(Kind::App(Box::new(prim), args), *list, span))
    }

    /// An argument of `shape` as a copy gets it, its values new parameters added to `params`.
    fn parameter(&mut self, name: Symbol, shape: &Shape, params: &mut Vec<Var>) -> Held {
        match shape {
            &Shape::Any(ty) => {
                let v = self.from.var(name, ty);
                params.push(v);
                Held::Any(Term::new(Kind::Var(v), ty, ByteRange::default()))
            }
            Shape::Fn(head, held, ty) => {
                let held = held.iter().map(|s| self.parameter(name, s, params)).collect();
                Held::Fn(Known { head: *head, held, ty: *ty })
            }
        }
    }

    fn arity(&self, head: Head) -> usize {
        match head {
            Head::Def(d) => self.from.defs[d].params.len(),
            Head::Prim(p) => p.info().params.len(),
        }
    }

    /// A copy of variable `v` for its binding in the copy.
    fn bind(&mut self, v: Var) -> Var {
        let (name, ty) = self.from.vars[v.0 as usize];
        let copy = self.from.var(name, ty);
        self.env.insert(v, Binding::Var(copy));
        copy
    }

    /// Variable `v`, which holds data.
    fn data(&self, v: Var) -> Var {
        match self.env[&v] {
            Binding::Var(v) => v,
            Binding::Fn(_) => unreachable!("a function has no fields or cases"),
        }
    }

    /// `t` copied, as the function it is if that is known.
    fn held(&mut self, t: &Term) -> Held {
        let known = |head| Held::Fn(Known { head, held: Vec::new(), ty: t.ty });
        match &t.kind {
            Kind::Var(v) => match &self.env[v] {
                Binding::Fn(k) => Held::Fn(k.clone()),
                Binding::Var(v) => Held::Any(Term::new(Kind::Var(*v), t.ty, t.span)),
            },
            Kind::Global(d) if !self.from.defs[*d].params.is_empty() => known(Head::Def(*d)),
            Kind::Prim(p) if !p.info().params.is_empty() => known(Head::Prim(*p)),
            Kind::App(f, args) => match self.held(f) {
                Held::Fn(k) => {
                    let args = args.iter().map(|a| self.held(a)).collect();
                    self.call(k, args, t.ty, t.span)
                }
                Held::Any(f) => {
                    let args = args.iter().map(|a| self.copy(a)).collect();
                    Held::Any(Term::new(Kind::App(Box::new(f), args), t.ty, t.span))
                }
            },
            _ => Held::Any(self.copy_node(t)),
        }
    }

    /// Known function `k` applied to `args`, of type `ty`: a function still if it lacks some,
    /// else its call.
    fn call(&mut self, mut k: Known, args: Vec<Held>, ty: TypeId, span: ByteRange) -> Held {
        let lacks = self.arity(k.head) - k.held.len();
        k.held.extend(args);
        if k.held.len() < self.arity(k.head) {
            if k.held.iter().map(Held::width).sum::<usize>() >= WIDTH {
                k.held = k.held.into_iter().map(|h| Held::Any(self.value(h, span))).collect();
            }
            return Held::Fn(Known { ty, ..k });
        }
        let rest = k.held.split_off(self.arity(k.head));
        let result = parameters(&self.from.core, k.ty, lacks).1;
        let call = self.saturated(k.head, k.held, result, span);
        if rest.is_empty() {
            return Held::Any(call);
        }
        let rest = rest.into_iter().map(|h| self.value(h, span)).collect();
        Held::Any(Term::new(Kind::App(Box::new(call), rest), ty, span))
    }

    /// The call of `head` on `args`, as many as it takes: of its copy for their shapes.
    fn saturated(&mut self, head: Head, args: Vec<Held>, result: TypeId, span: ByteRange) -> Term {
        let func = match head {
            Head::Prim(p) => {
                let args: Vec<Term> = args.into_iter().map(|h| self.value(h, span)).collect();
                let types: Vec<TypeId> = args.iter().map(|a| a.ty).collect();
                let ty = self.from.core.types.arrows(&types, result);
                return Term::new(Kind::App(Box::new(Term::new(Kind::Prim(p), ty, span)), args), result, span);
            }
            Head::Def(d) => d,
        };
        let full = self.size > self.limit;
        let args: Vec<Held> = (args.into_iter())
            .map(|h| match h {
                Held::Fn(_) if full || h.depth() > DEPTH => Held::Any(self.value(h, span)),
                h => h,
            })
            .collect();
        let mut args = args;
        let mut shapes: Rc<[Shape]> = args.iter().map(Held::shape).collect();
        if args.iter().any(|h| h.width() > 1) && !self.copies.contains_key(&(func, Rc::clone(&shapes))) {
            let defs = &self.from.defs;
            let left = self.nested.entry(func).or_insert_with(|| if calls(&defs[func].body, func) { LOOPS } else { COPIES });
            if *left > 0 {
                *left -= 1;
            } else {
                args = args.into_iter().map(|h| self.shallow(h, span)).collect();
                shapes = args.iter().map(Held::shape).collect();
            }
        }
        let copy = self.demand(func, shapes);
        let mut values = Vec::new();
        args.into_iter().for_each(|h| h.values(&mut values));
        if values.is_empty() {
            // It still takes something, so that it runs when it is called (`copy_of`).
            values.push(Term::new(Kind::Int(0), self.int(), span));
        }
        let types: Vec<TypeId> = values.iter().map(|a| a.ty).collect();
        let ty = self.from.core.types.arrows(&types, result);
        Term::new(Kind::App(Box::new(Term::new(Kind::Global(copy), ty, span)), values), result, span)
    }

    /// `h` with the functions it holds closures.
    fn shallow(&mut self, h: Held, span: ByteRange) -> Held {
        match h {
            Held::Fn(k) => {
                let held = k.held.into_iter().map(|h| Held::Any(self.value(h, span))).collect();
                Held::Fn(Known { held, ..k })
            }
            any => any,
        }
    }

    fn int(&mut self) -> TypeId {
        self.from.core.types.intern(Type::Int)
    }

    /// `h` as an ordinary value: a function holding something is a closure of its copy for what
    /// it holds.
    fn value(&mut self, h: Held, span: ByteRange) -> Term {
        let k = match h {
            Held::Any(t) => return t,
            Held::Fn(k) => k,
        };
        if k.held.is_empty() {
            let kind = match k.head {
                Head::Def(d) => Kind::Global(self.generic(d)),
                Head::Prim(p) => Kind::Prim(p),
            };
            return Term::new(kind, k.ty, span);
        }
        let ty = k.ty;
        let mut lets = Vec::new();
        let mut k = self.kept(k, &mut lets, span);
        let missing = self.arity(k.head) - k.held.len();
        let (types, result) = parameters(&self.from.core, ty, missing);
        let params: Vec<Var> = types.iter().map(|&t| self.from.var(NO_NAME, t)).collect();
        for (&p, &t) in params.iter().zip(&types) {
            k.held.push(Held::Any(Term::new(Kind::Var(p), t, span)));
        }
        let body = self.saturated(k.head, k.held, result, span);
        let closure = Term::new(Kind::Lam(params, Box::new(body)), ty, span);
        wrap(lets, closure)
    }

    /// `k` with every value it holds an atom: the others are bound first, in `lets`.
    fn kept(&mut self, k: Known, lets: &mut Vec<(Var, Term)>, span: ByteRange) -> Known {
        let held = k.held.into_iter().map(|h| match h {
            Held::Any(t) if t.is_atom() => Held::Any(t),
            Held::Any(t) => {
                let (ty, v) = (t.ty, self.from.var(NO_NAME, t.ty));
                lets.push((v, t));
                Held::Any(Term::new(Kind::Var(v), ty, span))
            }
            Held::Fn(k) => Held::Fn(self.kept(k, lets, span)),
        });
        Known { held: held.collect(), ..k }
    }

    fn copy(&mut self, t: &Term) -> Term {
        let h = self.held(t);
        self.value(h, t.span)
    }

    /// `t`, not a function, copied.
    fn copy_node(&mut self, t: &Term) -> Term {
        let kind = match &t.kind {
            Kind::Global(d) => Kind::Global(self.generic(*d)),
            Kind::Let(v, value, body) => {
                let mut lets = Vec::new();
                match self.held(value) {
                    Held::Fn(k) => {
                        let k = self.kept(k, &mut lets, t.span);
                        self.env.insert(*v, Binding::Fn(k));
                    }
                    Held::Any(value) => {
                        let v = self.bind(*v);
                        lets.push((v, value));
                    }
                }
                let body = self.copy(body);
                return wrap(lets, body);
            }
            Kind::Con(tag, args) => Kind::Con(*tag, self.all(args)),
            Kind::Record(args) => Kind::Record(self.all(args)),
            Kind::Field { of, tag, index } => {
                Kind::Field { of: self.data(*of), tag: *tag, index: *index }
            }
            Kind::Access { of, field } => Kind::Access { of: self.data(*of), field: *field },
            Kind::Update { of, fields } => {
                let fields = fields.iter().map(|(f, x)| (*f, self.copy(x))).collect();
                Kind::Update { of: self.data(*of), fields }
            }
            Kind::Switch(on, arms) => {
                let arms = arms.iter().map(|(test, x)| (*test, self.copy(x))).collect();
                Kind::Switch(self.data(*on), arms)
            }
            Kind::Join { label, params, rhs, body } => {
                let copy = self.from.label();
                self.labels.insert(*label, copy);
                let body = Box::new(self.copy(body));
                let params = params.iter().map(|&p| self.bind(p)).collect();
                Kind::Join { label: copy, params, rhs: Box::new(self.copy(rhs)), body }
            }
            Kind::Jump(label, args) => Kind::Jump(self.labels[label], self.all(args)),
            Kind::Lam(..) | Kind::LetRec(..) => unreachable!("lifted"),
            Kind::Var(_) | Kind::App(..) => unreachable!("held copies them"),
            leaf => leaf.clone(),
        };
        Term::new(kind, t.ty, t.span)
    }

    fn all(&mut self, args: &[Term]) -> Vec<Term> {
        args.iter().map(|a| self.copy(a)).collect()
    }
}

/// Whether `t` names `d`.
fn calls(t: &Term, d: DefId) -> bool {
    let mut found = matches!(t.kind, Kind::Global(g) if g == d);
    t.each_child(|x| found = found || calls(x, d));
    found
}

/// `body` under `lets`, the first outermost.
fn wrap(lets: Vec<(Var, Term)>, body: Term) -> Term {
    lets.into_iter().rev().fold(body, |body, (v, value)| {
        let (ty, span) = (body.ty, body.span);
        Term::new(Kind::Let(v, Box::new(value), Box::new(body)), ty, span)
    })
}
