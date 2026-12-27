//! Fusion: a function that takes a structure apart, called on what another builds, becomes one
//! function that never makes it (Wadler, "Deforestation: Transforming Programs to Eliminate
//! Trees", Theoretical Computer Science 1990, by folding and unfolding as in Burstall and
//! Darlington 1977). `List.foldl f 0 (List.map g (List.range 1 n))` is a loop over an integer.
//!
//! Take a recursive *consumer* `f`, which decides on its parameter `p`, and a recursive
//! *producer* `g`, some of whose results are constructors holding a call of `g`. For
//! `f a (g b)` there is the function `h a b`: the body of `g` with `f a` applied to each of its
//! results. Where the result is a constructor, that is the body of `f` with the constructor known,
//! so its decisions on `p` are made; where the result is a call of `g`, and where `f` goes on with
//! the call of `g` a constructor held, it is a call of `h` again. Any other result is given to `f`.
//!
//! The producer's steps then run between the consumer's, and not at all once the consumer stops,
//! so it must have no effect and no trap ([`Fuser::quiet`]); and the consumer must be the only one
//! to use what it makes.
//!
//! `h` can be a consumer or producer in turn, so a pipeline becomes one function, stage by stage.
//! While the body of `h` is made, `h` is not fused further, and stages are at most [`STAGES`], so
//! fusing ends.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ByteRange, IndexVec};
use nuni_core::{Core, DefId, Test, TypeId};

use crate::simplify::{callees_first, reached, rename};
use crate::term::{Function, Kind, Program, Term, Var, deep};

/// The most functions one is fused of.
const STAGES: u32 = 12;
/// The most nodes a fused function may start with.
const LARGE: usize = 4000;

/// `core`, a monomorphic program, and `roots` in it, its pipelines fused.
pub fn fuse(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let program = Program::new(core);
        let mut recursive: IndexVec<DefId, bool> = program.defs.iter().map(|_| false).collect();
        let order = callees_first(&program, roots);
        for &(d, r) in &order {
            recursive[d] = r;
        }
        let quiet = quiet(&program);
        let stages = program.defs.iter().map(|_| 1).collect();
        let mut fuser =
            Fuser { program, recursive, quiet, stages, fused: HashMap::default(), open: Vec::new() };
        for (d, _) in order {
            let body = std::mem::replace(&mut fuser.program.defs[d].body, hollow());
            // A function is whole again before another's code is made of it.
            fuser.program.defs[d].body = body.clone();
            fuser.program.defs[d].body = fuser.term(unaliased(body));
        }
        let (program, roots) = reached(fuser.program, roots);
        (program.core(), roots)
    })
}

/// A place for a term taken out.
fn hollow() -> Term {
    Term::new(Kind::Fail, TypeId(0), ByteRange::default())
}

/// Which definitions have no effect and no trap, but for running out of stack or memory, or never
/// ending: how many parameters those take. The greatest answer, so functions calling each other count as such together.
fn quiet(program: &Program) -> IndexVec<DefId, Option<usize>> {
    let mut quiet: IndexVec<DefId, Option<usize>> = program.defs.iter().map(|f| Some(f.params.len())).collect();
    loop {
        let mut changed = false;
        for (d, f) in program.defs.iter_enumerated() {
            if quiet[d].is_some() && !is_quiet(&f.body, &quiet) {
                quiet[d] = None;
                changed = true;
            }
        }
        if !changed {
            return quiet;
        }
    }
}

/// Those of `values` that take no parameters and whose evaluation does something: these are evaluated also if
/// nothing is left that reads them (`eval.top`).
pub(crate) fn working(core: &Core, values: &[DefId]) -> Vec<DefId> {
    deep(|| {
        let program = Program::new(core);
        let quiet = quiet(&program);
        let works = |d: &DefId| program.defs[*d].params.is_empty() && quiet[*d].is_none();
        values.iter().copied().filter(works).collect()
    })
}

/// `core` with only what `roots` reach.
pub(crate) fn only(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let (program, roots) = reached(Program::new(core), roots);
        (program.core(), roots)
    })
}

/// Whether evaluating `t` has no effect and no trap, given which definitions' code has none.
fn is_quiet(t: &Term, quiet: &IndexVec<DefId, Option<usize>>) -> bool {
    let head = match &t.kind {
        Kind::Fail => false,
        Kind::Lam(..) => return true,
        Kind::Prim(p) => p.info().pure,
        Kind::Global(d) => quiet[*d].is_some(),
        // What a call gives may do something when that is called.
        Kind::App(f, args) => match f.kind {
            Kind::Prim(p) => args.len() <= p.info().params.len(),
            Kind::Global(d) => quiet[d].is_some_and(|n| args.len() <= n),
            _ => false,
        },
        _ => true,
    };
    let mut all = head;
    t.each_child(|x| all = all && is_quiet(x, quiet));
    all
}

struct Fuser {
    program: Program,
    /// Whether each definition is in a recursive group.
    recursive: IndexVec<DefId, bool>,
    quiet: IndexVec<DefId, Option<usize>>,
    /// How many functions of the source each is fused of.
    stages: IndexVec<DefId, u32>,
    /// The function of each consumer, by the parameter it takes apart, and producer.
    fused: HashMap<(DefId, usize, DefId), DefId>,
    /// The fused functions whose bodies are being made.
    open: Vec<DefId>,
}

impl Fuser {
    /// `t` with the calls in it fused.
    fn term(&mut self, mut t: Term) -> Term {
        if let Kind::Let(x, value, body) = &mut t.kind
            && self.produced(value)
            && self.taken(body, *x) == Some(true)
        {
            let value = std::mem::replace(&mut **value, hollow());
            let mut body = std::mem::replace(&mut **body, hollow());
            self.put(&mut body, *x, &value);
            return self.term(body);
        }
        if let Some(call) = self.call(&t) {
            return self.term(call);
        }
        t.each_child_mut(|x| {
            let old = std::mem::replace(x, hollow());
            *x = self.term(old);
        });
        t
    }

    /// Whether `t` is a call of a producer, and may run later than where it is.
    fn produced(&self, t: &Term) -> bool {
        match called(t) {
            Some((g, args)) => {
                args.len() == self.program.defs[g].params.len()
                    && self.producer(g)
                    && is_quiet(t, &self.quiet)
            }
            None => false,
        }
    }

    /// Whether each way through `t` uses `x` once at most, in a call that could be fused with what
    /// makes it and that runs at most once each time `t` does. None if none uses it.
    fn taken(&self, t: &Term, x: Var) -> Option<bool> {
        let own = match &t.kind {
            Kind::Var(v)
            | Kind::Field { of: v, .. }
            | Kind::Access { of: v, .. }
            | Kind::Update { of: v, .. }
            | Kind::Switch(v, _) => (*v == x).then_some(false),
            _ => None,
        };
        let mut found = own;
        let consumer = called(t).filter(|&(f, args)| args.len() == self.program.defs[f].params.len());
        let mut at = 0usize;
        t.each_child(|child| {
            // The first child of a call is what it calls.
            let argument = at.checked_sub(1);
            at += 1;
            let here = match (consumer, argument, &child.kind) {
                (Some((f, _)), Some(i), Kind::Var(v)) if *v == x => Some(self.consumer(f, i)),
                _ => self.taken(child, x),
            };
            found = match (found, here) {
                (None, here) => here,
                (found, None) => found,
                // Only one arm of a decision runs.
                (Some(a), Some(b)) => Some(a && b && matches!(t.kind, Kind::Switch(..))),
            };
        });
        match t.kind {
            Kind::Lam(..) | Kind::LetRec(..) => found.map(|_| false),
            _ => found,
        }
    }

    /// Puts `value` where `t` uses `x`.
    fn put(&mut self, t: &mut Term, x: Var, value: &Term) {
        if matches!(t.kind, Kind::Var(v) if v == x) {
            *t = self.program.again(value);
        } else {
            t.each_child_mut(|child| self.put(child, x, value));
        }
    }

    /// `t`, if it is a call of a consumer on what a producer makes, as a call of the two fused.
    fn call(&mut self, t: &Term) -> Option<Term> {
        let (f, args) = called(t)?;
        if args.len() != self.program.defs[f].params.len() {
            return None;
        }
        let i = (0..args.len()).find(|&i| self.produced(&args[i]) && self.consumer(f, i))?;
        let (g, held) = called(&args[i]).expect("a call");
        let h = self.fuse(f, i, g)?;
        let mut all: Vec<Term> = args.to_vec();
        all.splice(i..=i, held.iter().cloned());
        let ty = self.program.defs[h].body.ty;
        let params = self.program.defs[h].params.clone();
        let function = self.program.function_type(&params, ty);
        let function = Term::new(Kind::Global(h), function, t.span);
        Some(Term::new(Kind::App(Box::new(function), all), t.ty, t.span))
    }

    /// Whether `f` is recursive and decides on its parameter `i`.
    fn consumer(&self, f: DefId, i: usize) -> bool {
        fn decides(t: &Term, p: Var) -> bool {
            if matches!(t.kind, Kind::Lam(..)) {
                return false;
            }
            let mut found = matches!(t.kind, Kind::Switch(v, _) if v == p);
            t.each_child(|x| found = found || decides(x, p));
            found
        }
        let function = &self.program.defs[f];
        self.recursive[f] && !self.open.contains(&f) && decides(&function.body, function.params[i])
    }

    /// Whether some result of `g` is a constructor holding a call of `g`.
    fn producer(&self, g: DefId) -> bool {
        fn holds(t: &Term, g: DefId, calls: &mut Vec<Var>) -> bool {
            let is_call = |x: &Term, calls: &[Var]| match x.kind {
                Kind::Var(v) => calls.contains(&v),
                _ => called(x).is_some_and(|(d, _)| d == g),
            };
            match &t.kind {
                Kind::Let(v, value, body) => {
                    if is_call(value, calls) {
                        calls.push(*v);
                    }
                    holds(body, g, calls)
                }
                Kind::LetRec(_, body) => holds(body, g, calls),
                Kind::Switch(_, arms) => arms.iter().any(|(_, x)| holds(x, g, calls)),
                Kind::Join { rhs, body, .. } => holds(rhs, g, calls) || holds(body, g, calls),
                Kind::Con(_, args) => args.iter().any(|x| is_call(x, calls)),
                _ => false,
            }
        }
        self.recursive[g] && !self.open.contains(&g) && holds(&self.program.defs[g].body, g, &mut Vec::new())
    }

    /// The function `f` and `g` are fused in, `f` taking apart its parameter `i`: its parameters
    /// are those of `f` with those of `g` in the place of that one. None if it would be too large.
    fn fuse(&mut self, f: DefId, i: usize, g: DefId) -> Option<DefId> {
        if let Some(&h) = self.fused.get(&(f, i, g)) {
            return Some(h);
        }
        let stages = self.stages[f] + self.stages[g];
        let results = constructors(&self.program.defs[g].body);
        let size = self.program.defs[g].body.size() + results * self.program.defs[f].body.size();
        if stages > STAGES || size > LARGE {
            return None;
        }
        let (site, rank) = (self.program.defs[f].site, self.program.defs[f].rank);
        let ty = self.program.defs[f].body.ty;
        let consumed = self.program.defs[f].params.clone();
        let consumed: Vec<Var> = consumed.into_iter().map(|p| self.program.fresh(p)).collect();
        let (made, body) = self.program.copy(g);
        let mut params = consumed.clone();
        params.splice(i..=i, made);
        let params_len = params.len();
        let hole = Term::new(Kind::Fail, ty, body.span);
        let h = self.program.defs.push(Function { site, rank, params, body: hole });
        self.recursive.push(true);
        self.quiet.push(self.quiet[f].and(self.quiet[g]).map(|_| params_len));
        self.stages.push(stages);
        self.fused.insert((f, i, g), h);
        let body = self.apply(&Consumer { f, i, args: consumed }, body);
        self.open.push(h);
        let body = self.term(unaliased(body));
        self.open.pop();
        self.program.defs[h].body = body;
        Some(h)
    }

    /// `t`, code giving a result of the producer, with the consumer applied to that.
    fn apply(&mut self, c: &Consumer, mut t: Term) -> Term {
        let ty = self.program.defs[c.f].body.ty;
        match &mut t.kind {
            Kind::Let(_, _, body) | Kind::LetRec(_, body) => self.apply_in(c, body),
            Kind::Switch(_, arms) => arms.iter_mut().for_each(|(_, x)| self.apply_in(c, x)),
            Kind::Join { rhs, body, .. } => {
                self.apply_in(c, rhs);
                self.apply_in(c, body);
            }
            // Its join point has the consumer applied; a trap never gives a result.
            Kind::Jump(..) | Kind::Fail => {}
            Kind::Con(tag, args) => {
                let (tag, args) = (*tag, std::mem::take(args));
                return self.known(c, tag, args, t.ty, t.span);
            }
            _ => {
                let span = t.span;
                return self.consume(c, t, span);
            }
        }
        t.ty = ty;
        t
    }

    fn apply_in(&mut self, c: &Consumer, t: &mut Term) {
        let old = std::mem::replace(t, hollow());
        *t = self.apply(c, old);
    }

    /// The consumer called on `value`.
    fn consume(&mut self, c: &Consumer, value: Term, span: ByteRange) -> Term {
        let params = self.program.defs[c.f].params.clone();
        let ty = self.program.defs[c.f].body.ty;
        let function = self.program.function_type(&params, ty);
        let mut args: Vec<Term> = (c.args.iter())
            .map(|&v| Term::new(Kind::Var(v), self.program.type_of(v), span))
            .collect();
        args[c.i] = value;
        let function = Term::new(Kind::Global(c.f), function, span);
        Term::new(Kind::App(Box::new(function), args), ty, span)
    }

    /// The consumer's body, what it takes apart being constructor `tag` of `args`, of type `ty`.
    fn known(&mut self, c: &Consumer, tag: u32, args: Vec<Term>, ty: TypeId, span: ByteRange) -> Term {
        let (params, mut body) = self.program.copy(c.f);
        let mut lets: Vec<(Var, Term)> = Vec::new();
        for (k, (&p, &a)) in params.iter().zip(&c.args).enumerate() {
            if k != c.i {
                lets.push((p, Term::new(Kind::Var(a), self.program.type_of(a), span)));
            }
        }
        // The producer's order: its fields are made before the consumer goes on.
        let mut fields = Vec::new();
        for a in args {
            if a.is_atom() {
                fields.push(a);
                continue;
            }
            let v = self.program.var(nuni_base::NO_NAME, a.ty);
            fields.push(Term::new(Kind::Var(v), a.ty, a.span));
            lets.push((v, a));
        }
        let p = params[c.i];
        if decide(&mut body, p, tag, &fields) {
            lets.push((p, Term::new(Kind::Con(tag, fields), ty, span)));
        }
        lets.into_iter().rev().fold(body, |body, (v, value)| {
            let ty = body.ty;
            Term::new(Kind::Let(v, Box::new(value), Box::new(body)), ty, span)
        })
    }
}

/// A consumer, the parameter it takes apart, and what the others are where it is applied.
struct Consumer {
    f: DefId,
    i: usize,
    args: Vec<Var>,
}

/// The function `t` calls and its arguments, if it is a call of a definition.
fn called(t: &Term) -> Option<(DefId, &[Term])> {
    match &t.kind {
        Kind::App(f, args) => match f.kind {
            Kind::Global(d) => Some((d, args)),
            _ => None,
        },
        _ => None,
    }
}

/// `t` without other names for a variable, which would hide what uses it.
fn unaliased(mut t: Term) -> Term {
    while let Kind::Let(x, value, body) = &mut t.kind
        && let Kind::Var(v) = value.kind
    {
        let mut body = std::mem::replace(&mut **body, hollow());
        rename(&mut body, *x, v);
        t = body;
    }
    t.each_child_mut(|x| *x = unaliased(std::mem::replace(x, hollow())));
    t
}

/// How many results of code `t` are constructors.
fn constructors(t: &Term) -> usize {
    match &t.kind {
        Kind::Let(_, _, body) | Kind::LetRec(_, body) => constructors(body),
        Kind::Switch(_, arms) => arms.iter().map(|(_, x)| constructors(x)).sum(),
        Kind::Join { rhs, body, .. } => constructors(rhs) + constructors(body),
        Kind::Con(..) => 1,
        _ => 0,
    }
}

/// Makes the decisions `t` makes on `p`, constructor `tag` of `fields`, atoms, and puts those
/// for the fields it reads of it: whether it still uses `p`.
fn decide(t: &mut Term, p: Var, tag: u32, fields: &[Term]) -> bool {
    while let Kind::Switch(v, arms) = &mut t.kind
        && *v == p
    {
        let taken = arms.iter().position(|(test, _)| match test {
            Test::Tag(k) => *k == tag,
            _ => true,
        });
        let taken = taken.expect("a decision on a union's constructors has an arm for each");
        *t = arms.swap_remove(taken).1;
    }
    match t.kind {
        Kind::Field { of, index, .. } if of == p => {
            t.kind = fields[index as usize].kind.clone();
            false
        }
        Kind::Var(v) => v == p,
        _ => {
            let mut uses = false;
            t.each_child_mut(|x| uses |= decide(x, p, tag, fields));
            uses
        }
    }
}
