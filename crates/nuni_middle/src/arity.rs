//! Functions that return functions take their arguments at once: `f a = let e = .. in \s -> b`
//! becomes `f a s = let e = .. in b`, so a call with both makes no closure (Gill, "Cheap
//! Deforestation for Non-strict Functional Languages", 1996, on eta-expansion; Breitner, "Call
//! Arity", TFP 2014). Steps of a parser or of a computation with a state, `State -> Step a`, are
//! written as such functions and nearly always run where they are made.
//!
//! A definition takes more arguments if one of these holds:
//!   - what it does before it has its result is little (a decision, a field, a small object), so doing it
//!     again at each call of a result kept costs no more than calling a closure does, and the result holds what the
//!     definition was given anyway: held for longer, it could not be changed in place in the meantime;
//!   - each use of it in the program gives it those arguments, themselves worked out without an effect: what it
//!     does before then still comes in its turn.
//!
//! Which calls make a function depends on how many arguments what they call takes. What costs little is found
//! from nothing up, so a function that gets to its result by calling itself, which may take long, is not
//! among it. The uses are found from the top down: all definitions are taken to take as many arguments as
//! their types say, and then as few as is needed (a greatest fixed point), so functions that call each other
//! are found too.

use nuni_base::{ByteRange, IndexVec};
use nuni_core::{Core, DefId, Type, TypeId};

use crate::term::{Function, Kind, Program, Term, Var};

/// The most objects made again at each call.
const OBJECTS: usize = 3;
/// More arguments than any function takes: what gives no function does not say how many.
const ANY: usize = usize::MAX;

/// `program`, which has no local functions, with the parameters its definitions lack. `roots`
/// are used from outside too.
pub(crate) fn arity(program: &mut Program, roots: &[DefId]) {
    let extra = Arity::find(program, roots).extra;
    for d in (0..program.defs.len() as u32).map(DefId) {
        if extra[d] == 0 {
            continue;
        }
        let mut body = std::mem::replace(&mut program.defs[d].body, nothing());
        let (name, span) = (program.defs[d].site.name, body.span);
        let (types, result) = parameters(&program.core, body.ty, extra[d]);
        let params: Vec<Var> = types.into_iter().map(|t| program.var(name, t)).collect();
        let args: Vec<Term> = params.iter().map(|&p| Term::new(Kind::Var(p), program.type_of(p), span)).collect();
        give(&mut body, &args, result);
        program.defs[d].body = body;
        program.defs[d].params.extend(params);
    }
}

/// A place for a term taken out.
fn nothing() -> Term {
    Term::new(Kind::Fail, TypeId(0), ByteRange::default())
}

/// `t`, a function, made its result for `args`, atoms, of type `ty`: each end of it is applied.
pub(crate) fn give(t: &mut Term, args: &[Term], ty: TypeId) {
    match &mut t.kind {
        Kind::Let(_, _, body) => give(body, args, ty),
        Kind::Switch(_, arms) => arms.iter_mut().for_each(|(_, x)| give(x, args, ty)),
        Kind::Join { rhs, body, .. } => {
            give(body, args, ty);
            give(rhs, args, ty);
        }
        Kind::Jump(..) | Kind::Fail => {}
        _ => {
            let span = t.span;
            *t = apply(std::mem::replace(t, nothing()), args.to_vec(), ty, span);
            return;
        }
    }
    t.ty = ty;
}

/// The types of the first `n` parameters of a function of type `ty`, and what is left.
pub(crate) fn parameters(core: &Core, mut ty: TypeId, n: usize) -> (Vec<TypeId>, TypeId) {
    let mut params = Vec::with_capacity(n);
    for _ in 0..n {
        let Type::Fn([a, r]) = core.types[ty] else { unreachable!("a function's type") };
        params.push(a);
        ty = r;
    }
    (params, ty)
}

/// `f` applied to `args`, one application if `f` is one.
pub(crate) fn apply(f: Term, args: Vec<Term>, ty: TypeId, span: ByteRange) -> Term {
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

struct Arity<'p> {
    program: &'p Program,
    /// How many more arguments each definition may take, as far as is known.
    extra: IndexVec<DefId, usize>,
    /// How many of them it may as it does little before: these alone make a call with fewer cost little.
    light: IndexVec<DefId, usize>,
}

/// What [`Arity::lacks`] learns on its way.
struct Ends {
    /// How many objects may still be made.
    objects: usize,
    /// Whether an end is a function of which nothing is known.
    unknown: bool,
}

impl Arity<'_> {
    fn find<'p>(program: &'p Program, roots: &[DefId]) -> Arity<'p> {
        let core = &program.core;
        let most = program.defs.iter().map(|f| {
            let (mut ty, mut n) = (f.body.ty, 0);
            while let Type::Fn([_, r]) = core.types[ty] {
                (ty, n) = (r, n + 1);
            }
            n
        });
        let light = program.defs.iter().map(|_| 0).collect();
        let mut a = Arity { program, extra: most.collect(), light };
        a.find_light();
        a.find_extra(roots);
        a
    }

    /// Finds [`Arity::extra`], from the most there may be down.
    fn find_extra(&mut self, roots: &[DefId]) {
        let program = self.program;
        loop {
            let mut given: IndexVec<DefId, usize> = program.defs.iter().map(|_| ANY).collect();
            roots.iter().for_each(|&r| given[r] = 0);
            for (d, f) in program.defs.iter().enumerate() {
                self.uses(&f.body, self.extra[DefId(d as u32)], &mut given);
            }
            let mut same = true;
            for d in (0..program.defs.len() as u32).map(DefId) {
                let mut of = self.light[d];
                if !program.defs[d].params.is_empty() && given[d] != ANY {
                    of = of.max(given[d]);
                }
                let of = of.min(self.extra[d]);
                same &= of == self.extra[d];
                self.extra[d] = of;
            }
            if same {
                return;
            }
        }
    }

    /// Finds [`Arity::light`].
    fn find_light(&mut self) {
        loop {
            let mut same = true;
            for d in (0..self.program.defs.len() as u32).map(DefId).filter(|&d| self.extra[d] > 0) {
                let f = &self.program.defs[d];
                if !f.params.iter().all(|&p| is_whole(self.program, f, p)) {
                    continue;
                }
                // A value is worked out once, so all it takes to do so counts, and so do objects.
                let objects = if f.params.is_empty() { 0 } else { OBJECTS };
                let mut ends = Ends { objects, unknown: false };
                let of = match self.lacks(&f.body, &mut ends) {
                    ANY => 0,
                    // Such a function may do much once it has one argument.
                    n if ends.unknown => n.min(1),
                    n => n,
                };
                let of = of.min(self.extra[d]);
                if of > self.light[d] {
                    (self.light[d], same) = (of, false);
                }
            }
            if same {
                return;
            }
        }
    }

    /// How many arguments `f` takes before it does much, if it is a definition or a primitive that takes some.
    fn takes(&self, f: &Term) -> Option<usize> {
        let n = match f.kind {
            Kind::Global(d) => self.program.defs[d].params.len() + self.light[d],
            Kind::Prim(p) => p.info().params.len(),
            _ => 0,
        };
        (n > 0).then_some(n)
    }

    /// How many arguments `t`, a function, still lacks at each of its ends, if little is done before;
    /// [`ANY`] if none of them says.
    fn lacks(&self, t: &Term, ends: &mut Ends) -> usize {
        match &t.kind {
            Kind::Let(_, value, body) if self.cheap(value, &mut ends.objects) => self.lacks(body, ends),
            Kind::Switch(_, arms) => arms.iter().map(|(_, x)| self.lacks(x, ends)).min().unwrap_or(0),
            Kind::Join { rhs, body, .. } => self.lacks(body, ends).min(self.lacks(rhs, ends)),
            Kind::Jump(_, args) if args.iter().all(|x| self.cheap(x, &mut ends.objects)) => ANY,
            Kind::Fail => ANY,
            Kind::Var(_) => {
                ends.unknown = true;
                ANY
            }
            _ => self.partial(t, &mut ends.objects).unwrap_or(0),
        }
    }

    /// How many arguments `t` lacks, if it is a known function applied to too few, which cost little.
    fn partial(&self, t: &Term, objects: &mut usize) -> Option<usize> {
        let (f, args) = match &t.kind {
            Kind::App(f, args) => (&**f, &args[..]),
            _ => (t, &[][..]),
        };
        let takes = self.takes(f)?;
        (args.len() < takes && args.iter().all(|x| self.cheap(x, objects))).then(|| takes - args.len())
    }

    /// Whether `t` costs little to work out again, with at most `objects` made.
    fn cheap(&self, t: &Term, objects: &mut usize) -> bool {
        match &t.kind {
            Kind::Field { .. } | Kind::Access { .. } => true,
            Kind::Con(_, args) | Kind::Record(args) if args.is_empty() => true,
            Kind::Con(..) | Kind::Record(_) | Kind::Update { .. } => {
                let left = objects.checked_sub(1);
                *objects = left.unwrap_or(0);
                let mut all = left.is_some();
                t.each_child(|x| all = all && self.cheap(x, objects));
                all
            }
            Kind::App(f, args) => {
                let small = match f.kind {
                    Kind::Prim(p) => p.is_light() && args.len() == p.info().params.len(),
                    _ => false,
                };
                small && args.iter().all(|x| self.cheap(x, objects)) || self.partial(t, objects).is_some()
            }
            _ => t.is_atom(),
        }
    }

    /// Whether working out `t` calls nothing but operations without an effect.
    fn runs_nothing(&self, t: &Term) -> bool {
        let mut all = match &t.kind {
            Kind::App(f, args) => match f.kind {
                Kind::Global(d) => args.len() < self.program.defs[d].params.len(),
                Kind::Prim(p) => p.info().pure && args.len() <= p.info().params.len(),
                _ => false,
            },
            // A value is worked out when it is first read.
            Kind::Global(d) => !self.program.defs[*d].params.is_empty(),
            Kind::Fail => false,
            _ => true,
        };
        t.each_child(|x| all = all && self.runs_nothing(x));
        all
    }

    /// Lowers `given` to how many arguments more than it has parameters each use of a definition in `t`
    /// gives it, `t` itself being given `more`.
    fn uses(&self, t: &Term, more: usize, given: &mut IndexVec<DefId, usize>) {
        let mut used = |d: DefId, args: usize| {
            given[d] = given[d].min(args.saturating_sub(self.program.defs[d].params.len()));
        };
        match &t.kind {
            Kind::Global(d) => used(*d, more),
            Kind::App(f, args) => {
                match f.kind {
                    Kind::Global(d) => used(d, args.len() + more),
                    // What `f` does comes before what its arguments do.
                    _ if args.iter().all(|x| self.runs_nothing(x)) => {
                        self.uses(f, args.len() + more, given)
                    }
                    _ => self.uses(f, 0, given),
                }
                args.iter().for_each(|x| self.uses(x, 0, given));
            }
            Kind::Let(_, value, body) => {
                self.uses(value, 0, given);
                self.uses(body, more, given);
            }
            Kind::Switch(_, arms) => arms.iter().for_each(|(_, x)| self.uses(x, more, given)),
            Kind::Join { rhs, body, .. } => {
                self.uses(body, more, given);
                self.uses(rhs, more, given);
            }
            _ => t.each_child(|x| self.uses(x, 0, given)),
        }
    }
}

/// Whether `f`'s result holds its parameter `p` as it is, however `f` ends, or `p` holds nothing that can be changed.
fn is_whole(program: &Program, f: &Function, p: Var) -> bool {
    fn ends(t: &Term, p: Var) -> bool {
        match &t.kind {
            Kind::Let(_, _, body) => ends(body, p),
            Kind::Switch(_, arms) => arms.iter().all(|(_, x)| ends(x, p)),
            Kind::Join { rhs, body, .. } => ends(rhs, p) && ends(body, p),
            Kind::Jump(..) | Kind::Fail => true,
            Kind::App(_, args) => args.iter().any(|x| matches!(x.kind, Kind::Var(v) if v == p)),
            Kind::Var(v) => *v == p,
            _ => false,
        }
    }
    matches!(program.core.types[program.type_of(p)], Type::Int | Type::Float | Type::Char) || ends(&f.body, p)
}
