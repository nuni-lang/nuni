//! Simplification: small functions, and those called once, are copied into their callers, and
//! what is then known is worked out here (Peyton Jones and Santos, "A Transformation-Based
//! Optimiser for Haskell", Science of Computer Programming 1998). A variable bound to an atom is
//! the atom; a field of an object just made is the value put in it; a decision on a known
//! constructor or literal is its arm. A decision on the result of a decision
//! ("case of case") is made where the first one ends: each arm becomes a join point taking the
//! fields it reads, and an end making a constructor jumps to its arm with them, so the object
//! is never made.
//!
//! Evaluation keeps its order: an argument that is not an atom is bound before the code that
//! took it, and only code with no effect ([`nuni_core::prim::PrimInfo::pure`]) that surely ends
//! is dropped when nothing uses it. Of a recursive group only functions with one use are copied, to that:
//! the group is entered from outside somewhere, so a cycle in it has a function with two, and copying ends.
//!
//! At the end each field is read where it is used ([`Simplifier::sink`]): a `case` that looks at
//! one field to choose its arm reads the others in the arm that needs them.
//!
//! Functions are taken callees first, so each is copied as simplified. In each a walk
//! ([`Simplifier::term`]) rewrites, and a second ([`Tidy`]) drops what is unused; the two run
//! until they find nothing, at most [`ROUNDS`] times.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ByteRange, IndexVec, NO_NAME, Symbol};
use nuni_core::{CONS, Core, DefId, Prim, StrId, Test, Type, TypeId, UnionId};

use crate::arity::give;
use crate::term::{Function, Kind, Label, Program, Term, Var, deep};

/// The most nodes a function copied to more than one place may have.
const SMALL: usize = 40;
/// The most nodes one copied to its only place may have, and a function copied into: a C
/// compiler takes more than linear time in a function's size.
const LARGE: usize = 4000;
/// The most nodes a join point copied to more than one jump may have.
const TINY: usize = 6;
const ROUNDS: usize = 4;

/// `core`, a monomorphic program, and `roots` in it, simplified. Only what the roots reach is
/// kept.
pub fn simplify(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    with(core, roots, false)
}

/// [`simplify`], and what makes an object moved into the decisions that follow it: each way that has a use for
/// it makes its own, and where another is changed for it, that may be done with by then. So `let more = List.push x xs in if done then
/// xs else go more` need not copy the list.
pub fn simplify_last(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    with(core, roots, true)
}

fn with(core: &Core, roots: &[DefId], last: bool) -> (Core, Vec<DefId>) {
    deep(|| {
        let program = Program::new(core);
        let order = callees_first(&program, roots);
        let mut s = Simplifier::new(program, &order, roots);
        s.last = last;
        for &(d, recursive) in &order {
            s.function(d, recursive);
        }
        let (program, roots) = reached(s.program, roots);
        (program.core(), roots)
    })
}

/// The definitions `roots` reach, each after those it uses but for recursion, and whether it is
/// in a recursive group (Tarjan's strongly connected components).
pub(crate) fn callees_first(program: &Program, roots: &[DefId]) -> Vec<(DefId, bool)> {
    struct Walk<'p> {
        program: &'p Program,
        /// Each definition's number and the lowest it reaches on the stack.
        seen: HashMap<DefId, (usize, usize)>,
        stack: Vec<DefId>,
        order: Vec<(DefId, bool)>,
    }
    impl Walk<'_> {
        fn visit(&mut self, d: DefId) -> usize {
            let n = self.seen.len();
            self.seen.insert(d, (n, n));
            self.stack.push(d);
            let (mut low, mut itself) = (n, false);
            for used in globals(&self.program.defs[d].body) {
                itself |= used == d;
                low = low.min(match self.seen.get(&used) {
                    None => self.visit(used),
                    Some(&(_, low)) => low,
                });
            }
            self.seen.insert(d, (n, low));
            if low == n {
                let at = self.stack.iter().rposition(|&x| x == d).expect("on the stack");
                let recursive = itself || self.stack.len() - at > 1;
                for x in self.stack.split_off(at) {
                    self.seen.insert(x, (n, usize::MAX));
                    self.order.push((x, recursive));
                }
                return usize::MAX;
            }
            low
        }
    }
    let mut walk = Walk { program, seen: HashMap::default(), stack: Vec::new(), order: Vec::new() };
    for &r in roots {
        if !walk.seen.contains_key(&r) {
            walk.visit(r);
        }
    }
    walk.order
}

/// The definitions `t` names, once per use, in order.
fn globals(t: &Term) -> Vec<DefId> {
    fn walk(t: &Term, out: &mut Vec<DefId>) {
        if let Kind::Global(d) = t.kind {
            out.push(d);
        }
        t.each_child(|x| walk(x, out));
    }
    let mut out = Vec::new();
    walk(t, &mut out);
    out
}

/// `program` without what `roots` do not reach, and the roots in it.
pub(crate) fn reached(mut program: Program, roots: &[DefId]) -> (Program, Vec<DefId>) {
    fn rename(t: &mut Term, ids: &HashMap<DefId, DefId>) {
        if let Kind::Global(d) = &mut t.kind {
            *d = ids[d];
        }
        t.each_child_mut(|x| rename(x, ids));
    }
    let mut keep: Vec<DefId> = callees_first(&program, roots).into_iter().map(|(d, _)| d).collect();
    // In their order in the program, which is the order values are computed in.
    keep.sort_unstable();
    let ids: HashMap<DefId, DefId> =
        keep.iter().enumerate().map(|(i, &d)| (d, DefId(i as u32))).collect();
    let mut defs = IndexVec::new();
    for &d in &keep {
        let hollow = Function { body: nothing(), params: Vec::new(), ..program.defs[d] };
        let mut f = std::mem::replace(&mut program.defs[d], hollow);
        rename(&mut f.body, &ids);
        defs.push(f);
    }
    program.defs = defs;
    (program, roots.iter().map(|r| ids[r]).collect())
}

/// A place for a term taken out.
fn nothing() -> Term {
    Term::new(Kind::Fail, TypeId(0), ByteRange::default())
}

/// What is known of a variable's value.
#[derive(Clone, Debug)]
enum Known {
    /// Constructor `tag` and its fields, atoms, those known. A record is constructor 0.
    Con(u32, Vec<Option<Term>>),
    Int(i64),
    Char(u32),
    Str(StrId),
    /// Another atom: a `Float`, a definition or a primitive.
    Atom(Term),
}

/// How a join point of the code read is copied to its jumps.
#[derive(Clone, Copy)]
enum Copied {
    /// Moved to its one jump.
    Once,
    /// To each.
    Each,
}

struct Simplifier {
    program: Program,
    /// Whether nothing is simplified after this.
    last: bool,
    /// Whether each definition may be copied to its uses.
    copied: IndexVec<DefId, bool>,
    /// Whether evaluating each definition's body has no effect and ends.
    pure: IndexVec<DefId, Option<usize>>,
    /// How many times each definition is named.
    uses: IndexVec<DefId, usize>,
    /// What each variable of the code read is in the code written: an atom.
    env: HashMap<Var, Term>,
    labels: HashMap<Label, Label>,
    /// The join points of the code read that are copied to their jumps, and the parameters and
    /// code of those met.
    inline: HashMap<Label, Copied>,
    code: HashMap<Label, (Vec<Var>, Term)>,
    /// What is known of the variables of the code written.
    known: HashMap<Var, Known>,
    /// The record that a variable of the code written is a changed copy of, and the fields changed,
    /// atoms: of those not used as a whole.
    changes: HashMap<Var, (Var, Vec<(Symbol, Term)>)>,
    /// The list that each variable, the rest of one, was read of.
    rests: HashMap<Var, Var>,
    /// How many nodes the function written has gained by copying.
    grown: usize,
    changed: bool,
}

impl Simplifier {
    fn new(program: Program, order: &[(DefId, bool)], roots: &[DefId]) -> Simplifier {
        let mut uses: IndexVec<DefId, usize> = program.defs.iter().map(|_| 0).collect();
        for &(d, _) in order {
            for g in globals(&program.defs[d].body) {
                uses[g] += 1;
            }
        }
        roots.iter().for_each(|&r| uses[r] += 1);
        // The others are known when they are simplified, before what they are copied to.
        let mut copied: IndexVec<DefId, bool> = program.defs.iter().map(|_| false).collect();
        for &(d, recursive) in order {
            let f = &program.defs[d];
            copied[d] = recursive && uses[d] == 1 && !f.params.is_empty() && f.body.fits(LARGE);
        }
        Simplifier {
            copied,
            pure: program.defs.iter().map(|_| None).collect(),
            uses,
            env: HashMap::default(),
            labels: HashMap::default(),
            inline: HashMap::default(),
            code: HashMap::default(),
            known: HashMap::default(),
            changes: HashMap::default(),
            rests: HashMap::default(),
            grown: 0,
            changed: false,
            last: false,
            program,
        }
    }

    /// Simplifies definition `d`, those it calls being simplified.
    fn function(&mut self, d: DefId, recursive: bool) {
        self.known.clear();
        self.changes.clear();
        self.grown = 0;
        let mut body = std::mem::replace(&mut self.program.defs[d].body, nothing());
        for _ in 0..ROUNDS {
            self.changed = false;
            self.env.clear();
            self.labels.clear();
            self.inline.clear();
            self.code.clear();
            for &p in &self.program.defs[d].params {
                let ty = self.program.type_of(p);
                self.env.insert(p, Term::new(Kind::Var(p), ty, ByteRange::default()));
            }
            self.joins(&body);
            body = self.term(body);
            let mut tidy = Tidy { pure: &self.pure, uses: HashMap::default(), jumps: HashMap::default(), changed: false };
            tidy.term(&mut body);
            if !(self.changed || tidy.changed) {
                break;
            }
        }
        self.rests.clear();
        self.rests(&body);
        let body = self.sink(body);
        let size = body.size();
        let f = &mut self.program.defs[d];
        f.body = body;
        let once = self.uses[d] == 1 && size <= LARGE;
        self.copied[d] = !f.params.is_empty() && (once || !recursive && size <= SMALL);
        self.pure[d] = (!recursive && is_pure(&f.body, &self.pure)).then_some(f.params.len());
    }

    /// `t` with each field read moved down to the first use of it, on each path that has one.
    fn sink(&mut self, mut t: Term) -> Term {
        t.each_child_mut(|x| *x = self.sink(std::mem::replace(x, nothing())));
        match t.kind {
            Kind::Let(v, value, body)
                if matches!(value.kind, Kind::Field { .. } | Kind::Access { .. }) =>
            {
                self.place(v, *value, *body)
            }
            Kind::Let(v, value, body) if self.last && self.makes(&value) => self.place(v, *value, *body),
            kind => Term { kind, ..t },
        }
    }

    /// `let v = value in t`, a read, placed as far down `t` as it goes. One of a list goes no further than
    /// a call that is given what follows in it: the list would be held until after the call, which
    /// could then change none of the rest in place. What makes an object goes over decisions and what they take
    /// alone: anything else could change what it is made of.
    fn place(&mut self, v: Var, value: Term, t: Term) -> Term {
        if let Kind::Let(_, x, _) = &t.kind
            && let Kind::Field { of, .. } = value.kind
            && self.is_list(of)
            && self.gives(x, of)
        {
            return wrap(vec![(v, value)], t);
        }
        let Term { kind, ty, span } = t;
        let kind = match kind {
            Kind::Let(w, x, body) if !uses(&x, v) && (changes_nothing(&x) || matches!(value.kind, Kind::Field { .. } | Kind::Access { .. })) => {
                Kind::Let(w, x, Box::new(self.place(v, value, *body)))
            }
            Kind::Switch(on, arms) if on != v && gains(&value, v, &arms) => {
                let mut out = Vec::with_capacity(arms.len());
                let mut first = true;
                for (test, mut arm) in arms {
                    if uses(&arm, v) {
                        // A variable is bound once: every arm but the first has its own.
                        let own = if first { v } else { self.fresh(v) };
                        if !first {
                            rename(&mut arm, v, own);
                            if let Some(&of) = self.rests.get(&v) {
                                self.rests.insert(own, of);
                            }
                        }
                        first = false;
                        arm = self.place(own, value.clone(), arm);
                    }
                    out.push((test, arm));
                }
                Kind::Switch(on, out)
            }
            Kind::Join { label, params, rhs, body } if !uses(&rhs, v) => {
                Kind::Join { label, params, rhs, body: Box::new(self.place(v, value, *body)) }
            }
            Kind::Join { label, params, rhs, body } if !uses(&body, v) => {
                Kind::Join { label, params, rhs: Box::new(self.place(v, value, *rhs)), body }
            }
            kind => return wrap(vec![(v, value)], Term { kind, ty, span }),
        };
        Term { kind, ty, span }
    }

    /// Whether `t` makes a record or a union's value, but not of a list, of what is there, or changes a list or a text by it.
    fn makes(&self, t: &Term) -> bool {
        let list = matches!(self.program.core.types[t.ty], Type::Union(UnionId::LIST, _));
        let made = matches!(&t.kind, Kind::Record(_) | Kind::Update { .. }) || matches!(&t.kind, Kind::Con(_, xs) if !xs.is_empty());
        let mut still = made && !list || changes(t);
        t.each_child(|x| still = still && is_still(x));
        still
    }

    fn is_list(&self, v: Var) -> bool {
        matches!(self.program.core.types[self.program.type_of(v)], Type::Union(UnionId::LIST, _))
    }

    /// Whether `t` gives `list`, or what is read of it, to something that may change it.
    fn gives(&self, t: &Term, list: Var) -> bool {
        let mut found = match &t.kind {
            Kind::App(f, args) if !matches!(f.kind, Kind::Prim(p) if !p.consumes()) => args.iter().any(|a| {
                let first = if let Kind::Var(v) | Kind::Field { of: v, .. } = a.kind { Some(v) } else { None };
                std::iter::successors(first, |v| self.rests.get(v).copied()).any(|v| v == list)
            }),
            _ => false,
        };
        t.each_child(|x| found = found || self.gives(x, list));
        found
    }

    /// Learns of each list bound in `t` that is the rest of another.
    fn rests(&mut self, t: &Term) {
        if let Kind::Let(v, value, _) = &t.kind
            && let Kind::Field { of, tag: CONS, index: 1 } = value.kind
            && self.is_list(of)
        {
            self.rests.insert(*v, of);
        }
        t.each_child(|x| self.rests(x));
    }

    /// Finds the join points of `t` to copy to their jumps: those with one, and tiny ones.
    fn joins(&mut self, t: &Term) {
        fn walk<'t>(t: &'t Term, jumps: &mut HashMap<Label, usize>, all: &mut Vec<(Label, &'t Term)>) {
            match &t.kind {
                Kind::Jump(l, _) => *jumps.entry(*l).or_default() += 1,
                Kind::Join { label, rhs, .. } => all.push((*label, rhs)),
                _ => {}
            }
            t.each_child(|x| walk(x, jumps, all));
        }
        let (mut jumps, mut all) = (HashMap::default(), Vec::new());
        walk(t, &mut jumps, &mut all);
        for (label, rhs) in all {
            if jumps.get(&label) == Some(&1) {
                self.inline.insert(label, Copied::Once);
            } else if rhs.fits(TINY) && !jumps_out(rhs) {
                self.inline.insert(label, Copied::Each);
            }
        }
    }

    fn fresh(&mut self, like: Var) -> Var {
        let (name, ty) = self.program.vars[like.0 as usize];
        self.program.var(name, ty)
    }

    /// The variable of the code written that `v`, read by a decision or for a field, is.
    fn of(&self, v: Var) -> Var {
        match self.env[&v].kind {
            Kind::Var(v) => v,
            ref k => unreachable!("{k:?} is read as an object"),
        }
    }

    /// Binds `v` of the code read to `value`, written: the bindings needed go to `lets`.
    fn bind(&mut self, v: Var, value: Term, lets: &mut Vec<(Var, Term)>) {
        let value = peel(value, lets);
        if let Kind::Var(_) = value.kind {
            self.changed = true;
            self.env.insert(v, value);
            return;
        }
        let ty = value.ty;
        let (w, span) = (self.fresh(v), value.span);
        let value = self.object(value, lets);
        let atom = Term::new(Kind::Var(w), ty, span);
        if let Some(k) = self.known_of(&value) {
            self.known.insert(w, k);
        }
        self.env.insert(v, atom);
        lets.push((w, value));
    }

    /// `value` with its fields, if it makes an object, bound to atoms.
    fn object(&mut self, value: Term, lets: &mut Vec<(Var, Term)>) -> Term {
        let kind = match value.kind {
            Kind::Con(tag, args) => Kind::Con(tag, self.atoms(args, lets)),
            Kind::Record(args) => Kind::Record(self.atoms(args, lets)),
            kind => kind,
        };
        Term { kind, ..value }
    }

    fn atoms(&mut self, args: Vec<Term>, lets: &mut Vec<(Var, Term)>) -> Vec<Term> {
        args.into_iter().map(|a| self.atom(a, lets)).collect()
    }

    /// `t`, written, as an atom, bound first if it is not one.
    fn atom(&mut self, t: Term, lets: &mut Vec<(Var, Term)>) -> Term {
        let t = peel(t, lets);
        if trivial(&t) {
            return t;
        }
        let v = self.program.var(NO_NAME, t.ty);
        let (ty, span) = (t.ty, t.span);
        let t = self.object(t, lets);
        if let Some(k) = self.known_of(&t) {
            self.known.insert(v, k);
        }
        lets.push((v, t));
        Term::new(Kind::Var(v), ty, span)
    }

    /// What is known of the value of `t`, written, its fields atoms.
    fn known_of(&self, t: &Term) -> Option<Known> {
        match &t.kind {
            Kind::Con(tag, args) => Some(Known::Con(*tag, args.iter().cloned().map(Some).collect())),
            Kind::Record(args) => Some(Known::Con(0, args.iter().cloned().map(Some).collect())),
            Kind::Int(n) => Some(Known::Int(*n)),
            Kind::Char(c) => Some(Known::Char(*c)),
            Kind::Str(s) => Some(Known::Str(*s)),
            Kind::Float(_) | Kind::Global(_) | Kind::Prim(_) => Some(Known::Atom(t.clone())),
            Kind::Var(v) => self.known.get(v).cloned(),
            _ => None,
        }
    }

    /// The code of `t`, read, simplified.
    fn term(&mut self, t: Term) -> Term {
        let (ty, span) = (t.ty, t.span);
        let kind = match t.kind {
            Kind::Var(v) => return self.variable(v, ty, span),
            Kind::Let(v, value, body) => return self.binding(v, *value, *body, ty, span),
            Kind::App(f, args) => return self.call(*f, args, ty, span),
            Kind::Switch(on, arms) => return self.switch(on, arms, ty, span),
            Kind::Global(d) => match self.literal(d) {
                Some(kind) => kind,
                None => t.kind,
            },
            Kind::Field { of, tag, index } => {
                let of = self.of(of);
                if let Some(x) = self.field(of, index as usize) {
                    return x;
                }
                Kind::Field { of, tag, index }
            }
            Kind::Access { of, field } => {
                let mut of = self.of(of);
                while let Some((base, changed)) = self.changes.get(&of) {
                    self.changed = true;
                    if let Some((_, x)) = changed.iter().find(|&&(f, _)| f == field) {
                        return x.clone();
                    }
                    of = *base;
                }
                let index = self.index(of, field);
                if let Some(x) = self.field(of, index) {
                    return x;
                }
                Kind::Access { of, field }
            }
            Kind::Update { of, fields } => return self.update(of, fields, ty, span),
            Kind::Con(tag, args) => Kind::Con(tag, self.all(args)),
            Kind::Record(args) => Kind::Record(self.all(args)),
            Kind::Lam(params, body) => {
                let params = params.into_iter().map(|p| self.parameter(p)).collect();
                Kind::Lam(params, Box::new(self.term(*body)))
            }
            Kind::LetRec(..) => unreachable!("lifted"),
            Kind::Join { label, params, rhs, body } => {
                if self.inline.contains_key(&label) {
                    self.changed = true;
                    self.code.insert(label, (params, *rhs));
                    return self.term(*body);
                }
                let to = self.program.label();
                self.labels.insert(label, to);
                let body = Box::new(self.term(*body));
                let params = params.into_iter().map(|p| self.parameter(p)).collect();
                Kind::Join { label: to, params, rhs: Box::new(self.term(*rhs)), body }
            }
            Kind::Jump(label, args) => {
                let args = self.all(args);
                let code = match self.inline.get(&label) {
                    None => return Term::new(Kind::Jump(self.labels[&label], args), ty, span),
                    Some(Copied::Once) => self.code.remove(&label),
                    Some(Copied::Each) => self.code.get(&label).cloned(),
                };
                let (params, rhs) = code.expect("a jump is in its join point's body");
                let mut lets = Vec::new();
                for (p, a) in params.into_iter().zip(args) {
                    self.bind(p, a, &mut lets);
                }
                return wrap(lets, self.term(rhs));
            }
            leaf => leaf,
        };
        Term::new(kind, ty, span)
    }

    /// The literal that `d` is, if it is one.
    fn literal(&self, d: DefId) -> Option<Kind> {
        let f = &self.program.defs[d];
        let literal = match &f.body.kind {
            Kind::Int(_) | Kind::Float(_) | Kind::Char(_) | Kind::Str(_) => true,
            Kind::Con(_, args) => args.is_empty(),
            _ => false,
        };
        (literal && f.params.is_empty()).then(|| f.body.kind.clone())
    }

    /// The place of `field` in the record `v` of the code written holds.
    fn index(&self, v: Var, field: Symbol) -> usize {
        let ty = self.program.type_of(v);
        self.program.core.types.field(ty, field).expect("a checked field").0
    }

    fn all(&mut self, args: Vec<Term>) -> Vec<Term> {
        args.into_iter().map(|a| self.term(a)).collect()
    }

    /// A parameter of the code written for `p` of the code read, of which nothing is known.
    fn parameter(&mut self, p: Var) -> Var {
        let v = self.fresh(p);
        self.env.insert(p, Term::new(Kind::Var(v), self.program.type_of(v), ByteRange::default()));
        v
    }

    /// Variable `v`, or the literal or constant it holds.
    fn variable(&mut self, v: Var, ty: TypeId, span: ByteRange) -> Term {
        let w = self.of(v);
        let kind = match self.known.get(&w) {
            Some(&Known::Int(n)) => Kind::Int(n),
            Some(&Known::Char(c)) => Kind::Char(c),
            Some(&Known::Str(s)) => Kind::Str(s),
            Some(Known::Atom(x)) => x.kind.clone(),
            Some(Known::Con(tag, fields)) if fields.is_empty() && self.is_union(ty) => Kind::Con(*tag, Vec::new()),
            _ => Kind::Var(w),
        };
        Term::new(kind, ty, span)
    }

    fn is_union(&self, ty: TypeId) -> bool {
        matches!(self.program.core.types[ty], Type::Union(..))
    }

    /// Field `index` of the object `v` of the code written holds, if it is known.
    fn field(&mut self, v: Var, index: usize) -> Option<Term> {
        let Some(Known::Con(_, fields)) = self.known.get(&v) else { return None };
        let x = fields.get(index)?.clone();
        self.changed |= x.is_some();
        x
    }

    fn update(&mut self, of: Var, fields: Vec<(Symbol, Term)>, ty: TypeId, span: ByteRange) -> Term {
        let mut of = self.of(of);
        let mut new: Vec<(Symbol, Term)> = fields.into_iter().map(|(f, x)| (f, self.term(x))).collect();
        while let Some((base, changed)) = self.changes.get(&of) {
            self.changed = true;
            for (f, x) in changed {
                if !new.iter().any(|(g, _)| g == f) {
                    new.push((*f, x.clone()));
                }
            }
            of = *base;
        }
        let old = match self.known.get(&of) {
            Some(Known::Con(_, old)) => old.iter().cloned().collect::<Option<Vec<Term>>>(),
            _ => None,
        };
        let Some(mut all) = old else {
            return Term::new(Kind::Update { of, fields: new }, ty, span);
        };
        self.changed = true;
        let mut lets = Vec::new();
        for (f, x) in new {
            let k = self.index(of, f);
            all[k] = self.atom(x, &mut lets);
        }
        wrap(lets, Term::new(Kind::Record(all), ty, span))
    }

    fn binding(&mut self, v: Var, value: Term, body: Term, ty: TypeId, span: ByteRange) -> Term {
        let mut lets = Vec::new();
        let value = peel(self.term(value), &mut lets);
        let body = match body.kind {
            Kind::Switch(on, arms)
                if on == v
                    && matches!(value.kind, Kind::Switch(..) | Kind::Join { .. })
                    && self.ends_known(&value) =>
            {
                self.changed = true;
                return wrap(lets, self.decide(v, value, arms, ty, span));
            }
            _ => body,
        };
        if let Kind::Update { of, fields } = value.kind {
            // A record only its fields are read of, or that another is made from, need not be made.
            let apart = !whole(&body, v);
            let fields = match apart {
                true => fields.into_iter().map(|(f, x)| (f, self.atom(x, &mut lets))).collect(),
                false => fields,
            };
            let changed = apart.then(|| fields.clone());
            self.bind(v, Term { kind: Kind::Update { of, fields }, ..value }, &mut lets);
            if let Some(changed) = changed {
                self.changes.insert(self.of(v), (of, changed));
            }
        } else {
            self.bind(v, value, &mut lets);
        }
        let body = self.term(body);
        wrap(lets, body)
    }

    /// Whether some end of `t`, written, is a known constructor or literal.
    fn ends_known(&self, t: &Term) -> bool {
        match &t.kind {
            Kind::Let(_, _, body) => self.ends_known(body),
            Kind::Switch(_, arms) => arms.iter().any(|(_, x)| self.ends_known(x)),
            Kind::Join { rhs, body, .. } => self.ends_known(rhs) || self.ends_known(body),
            Kind::Con(..) => true,
            _ => self.known_of(t).is_some(),
        }
    }

    /// `let v = value in switch v arms`, of the code read but for `value`, with each end of
    /// `value` going to its arm.
    fn decide(&mut self, v: Var, value: Term, arms: Vec<(Test, Term)>, ty: TypeId, span: ByteRange) -> Term {
        let mut targets = Vec::new();
        let mut joins = Vec::new();
        for (test, arm) in arms {
            let mut read = Reads { v, fields: Vec::new(), whole: false };
            read.term(&arm);
            let label = self.program.label();
            let w = self.fresh(v);
            self.env.insert(v, Term::new(Kind::Var(w), value.ty, value.span));
            let (params, takes) = if read.whole {
                if let Some(k) = tested(test) {
                    self.known.insert(w, k);
                }
                (vec![w], Takes::Whole)
            } else {
                let mut params = Vec::new();
                let mut fields = Vec::new();
                for &(index, ty) in &read.fields {
                    let p = self.program.var(NO_NAME, ty);
                    params.push(p);
                    if fields.len() <= index {
                        fields.resize(index + 1, None);
                    }
                    fields[index] = Some(Term::new(Kind::Var(p), ty, span));
                }
                let k = match test {
                    Test::Tag(tag) => Some(Known::Con(tag, fields)),
                    test => tested(test),
                };
                if let Some(k) = k {
                    self.known.insert(w, k);
                }
                (params, Takes::Fields(read.fields))
            };
            let rhs = self.term(arm);
            targets.push(Target { test, label, takes });
            joins.push((label, params, rhs));
        }
        let body = self.send(value, &targets, ty);
        joins.into_iter().fold(body, |body, (label, params, rhs)| {
            let kind = Kind::Join { label, params, rhs: Box::new(rhs), body: Box::new(body) };
            Term::new(kind, ty, span)
        })
    }

    /// `value`, written, with each end jumping to the target that takes it.
    fn send(&mut self, value: Term, targets: &[Target], ty: TypeId) -> Term {
        let span = value.span;
        let kind = match value.kind {
            Kind::Let(v, x, body) => Kind::Let(v, x, Box::new(self.send(*body, targets, ty))),
            Kind::Switch(on, arms) => {
                let arms = arms.into_iter().map(|(test, x)| (test, self.send(x, targets, ty)));
                Kind::Switch(on, arms.collect())
            }
            Kind::Join { label, params, rhs, body } => {
                let body = Box::new(self.send(*body, targets, ty));
                Kind::Join { label, params, rhs: Box::new(self.send(*rhs, targets, ty)), body }
            }
            Kind::Jump(..) | Kind::Fail => value.kind,
            _ => return self.end(value, targets, ty),
        };
        Term::new(kind, ty, span)
    }

    /// The jump of `end`, a value, to the target that takes it, chosen now if it is known.
    fn end(&mut self, end: Term, targets: &[Target], ty: TypeId) -> Term {
        let (span, of) = (end.span, end.ty);
        let mut lets = Vec::new();
        let end = self.object(end, &mut lets);
        let known = self.known_of(&end);
        let target = known.as_ref().and_then(|k| targets.iter().find(|t| t.test == Test::Default || takes(k, t.test) == Some(true)));
        let sure = known.as_ref().is_some_and(|k| targets.iter().all(|t| takes(k, t.test).is_some()));
        if let (Some(target), true) = (target, sure) {
            if let (Takes::Fields(reads), Some(Known::Con(_, fields))) = (&target.takes, &known) {
                let args: Option<Vec<Term>> =
                    reads.iter().map(|&(i, _)| fields.get(i).cloned().flatten()).collect();
                if let Some(args) = args {
                    return wrap(lets, Term::new(Kind::Jump(target.label, args), ty, span));
                }
            }
            if matches!(&target.takes, Takes::Fields(reads) if reads.is_empty()) {
                return wrap(lets, Term::new(Kind::Jump(target.label, Vec::new()), ty, span));
            }
        }
        let v = match end.kind {
            Kind::Var(v) => v,
            _ => {
                let v = self.program.var(NO_NAME, of);
                lets.push((v, end));
                v
            }
        };
        let whole = || Term::new(Kind::Var(v), of, span);
        let jump = |target: &Target| {
            let args = match &target.takes {
                Takes::Whole => vec![whole()],
                Takes::Fields(reads) => (reads.iter())
                    .map(|&(index, ty)| {
                        let Test::Tag(tag) = target.test else { unreachable!("fields of a constructor") };
                        Term::new(Kind::Field { of: v, tag, index: index as u32 }, ty, span)
                    })
                    .collect(),
            };
            Term::new(Kind::Jump(target.label, args), ty, span)
        };
        let body = match target {
            Some(target) if sure => jump(target),
            _ => {
                let arms = targets.iter().map(|t| (t.test, jump(t))).collect();
                Term::new(Kind::Switch(v, arms), ty, span)
            }
        };
        wrap(lets, body)
    }

    fn switch(&mut self, on: Var, mut arms: Vec<(Test, Term)>, ty: TypeId, span: ByteRange) -> Term {
        let v = self.of(on);
        let known = self.known.get(&v).cloned();
        if let Some(k) = &known {
            let mut sure = arms.iter().take_while(|(test, _)| takes(k, *test).is_some());
            if let Some(at) = sure.position(|(test, _)| takes(k, *test) == Some(true)) {
                self.changed = true;
                return self.term(arms.swap_remove(at).1);
            }
        }
        let mut out = Vec::with_capacity(arms.len());
        for (test, arm) in arms {
            // In the arm the variable is what the test says.
            match tested(test) {
                Some(k) if known.is_none() => self.known.insert(v, k),
                _ => None,
            };
            out.push((test, self.term(arm)));
            if known.is_none() {
                self.known.remove(&v);
            }
        }
        Term::new(Kind::Switch(v, out), ty, span)
    }

    fn call(&mut self, f: Term, args: Vec<Term>, ty: TypeId, span: ByteRange) -> Term {
        let f = self.term(f);
        let args = self.all(args);
        match f.kind {
            Kind::Global(d) if self.copied[d] && self.program.defs[d].params.len() == args.len() => {
                let size = self.program.defs[d].body.size();
                if self.grown + size <= LARGE {
                    self.grown += size;
                    self.changed = true;
                    let Function { params, body, .. } = self.program.defs[d].clone();
                    let mut lets = Vec::new();
                    for (p, a) in params.into_iter().zip(args) {
                        self.bind(p, a, &mut lets);
                    }
                    self.joins(&body);
                    return wrap(lets, self.term(body));
                }
                Term::new(Kind::App(Box::new(f), args), ty, span)
            }
            Kind::Lam(params, body) if params.len() == args.len() => {
                // The lambda is written: it is read again, once, with its parameters bound.
                self.changed = true;
                wrap(params.into_iter().zip(args).collect(), *body)
            }
            Kind::Prim(p) if let Some((sure, k)) = p.by_literal() && matches!(args.get(k), Some(Term { kind: Kind::Int(n), .. }) if *n != 0) => {
                self.changed = true;
                Term::new(Kind::App(Box::new(Term { kind: Kind::Prim(sure), ..f }), args), ty, span)
            }
            // What works out which function it is, and then calls it: each end is the call.
            Kind::Let(..) | Kind::Switch(..) | Kind::Join { .. } if args.iter().all(Term::is_atom) => {
                self.changed = true;
                let mut f = f;
                give(&mut f, &args, ty);
                f
            }
            _ => Term::new(Kind::App(Box::new(f), args), ty, span),
        }
    }
}

/// An arm made a join point ([`Simplifier::decide`]).
struct Target {
    test: Test,
    label: Label,
    takes: Takes,
}

/// What a [`Target`] takes.
enum Takes {
    /// The value tested.
    Whole,
    /// These of its fields, each with its type.
    Fields(Vec<(usize, TypeId)>),
}

/// What an arm reads of the variable `v` tested.
struct Reads {
    v: Var,
    /// The fields read, each with its type.
    fields: Vec<(usize, TypeId)>,
    /// Whether it is used other than for a field.
    whole: bool,
}

impl Reads {
    fn term(&mut self, t: &Term) {
        match &t.kind {
            Kind::Field { of, index, .. } if *of == self.v => {
                if !self.fields.iter().any(|&(i, _)| i == *index as usize) {
                    self.fields.push((*index as usize, t.ty));
                }
            }
            Kind::Var(v) | Kind::Access { of: v, .. } | Kind::Update { of: v, .. } | Kind::Switch(v, _)
                if *v == self.v =>
            {
                self.whole = true
            }
            _ => {}
        }
        t.each_child(|x| self.term(x));
    }
}

/// What a passed test says of the value tested.
fn tested(test: Test) -> Option<Known> {
    match test {
        Test::Tag(tag) => Some(Known::Con(tag, vec![None])),
        Test::Int(n) => Some(Known::Int(n)),
        Test::Char(c) => Some(Known::Char(c)),
        Test::Str(s) => Some(Known::Str(s)),
        Test::Default => None,
    }
}

/// Whether a value known as `k` passes `test`, if that is known. Literals are held once
/// each, but two of the same text may differ in where they are held.
fn takes(k: &Known, test: Test) -> Option<bool> {
    match (k, test) {
        (_, Test::Default) => Some(true),
        (Known::Con(a, _), Test::Tag(b)) => Some(*a == b),
        (Known::Int(a), Test::Int(b)) => Some(*a == b),
        (Known::Char(a), Test::Char(b)) => Some(*a == b),
        (Known::Str(a), Test::Str(b)) if *a == b => Some(true),
        _ => None,
    }
}

/// Whether `t` is an atom, or a constructor holding nothing, which is one in Low.
fn trivial(t: &Term) -> bool {
    t.is_atom() || matches!(&t.kind, Kind::Con(_, args) | Kind::Record(args) if args.is_empty())
}

/// `t` without the bindings around it, which go to `lets`.
pub(crate) fn peel(mut t: Term, lets: &mut Vec<(Var, Term)>) -> Term {
    while let Kind::Let(v, value, body) = t.kind {
        lets.push((v, *value));
        t = *body;
    }
    t
}

/// `body` under `lets`, the first outermost.
pub(crate) fn wrap(lets: Vec<(Var, Term)>, body: Term) -> Term {
    lets.into_iter().rev().fold(body, |body, (v, value)| {
        let (ty, span) = (body.ty, body.span);
        Term::new(Kind::Let(v, Box::new(value), Box::new(body)), ty, span)
    })
}

/// Whether evaluating `t` gives nothing away that could be changed. It may end the program.
fn changes_nothing(t: &Term) -> bool {
    let mut nothing = match &t.kind {
        Kind::App(f, _) => matches!(f.kind, Kind::Prim(p) if !p.consumes()),
        Kind::Lam(..) | Kind::LetRec(..) | Kind::Fail => false,
        _ => true,
    };
    t.each_child(|x| nothing = nothing && changes_nothing(x));
    nothing
}

/// Whether `t` is a list or a text that was changed, in place if nobody else has the old one.
fn changes(t: &Term) -> bool {
    matches!(&t.kind, Kind::App(f, _) if matches!(f.kind, Kind::Prim(p) if p.info().pure && p.consumes()))
}

/// Whether `value`, for `v`, is better made in `arms` than before. A change of a list or a text is if a way does without it, or still looks at the
/// old one.
fn gains(value: &Term, v: Var, arms: &[(Test, Term)]) -> bool {
    let Kind::App(_, args) = &value.kind else { return true };
    let old = match args[0].kind {
        Kind::Var(old) => Some(old),
        _ => None,
    };
    !changes(value) || arms.iter().any(|(_, arm)| !always(arm, v) || old.is_some_and(|old| uses(arm, old)))
}

/// Whether `t` uses `v` on each way through it, but for those that go to a join point, of which that is not found out.
fn always(t: &Term, v: Var) -> bool {
    match &t.kind {
        Kind::Fail => true,
        Kind::Let(_, x, body) => uses(x, v) || always(body, v),
        Kind::Switch(on, arms) => *on == v || arms.iter().all(|(_, arm)| always(arm, v)),
        Kind::Join { rhs, body, .. } => always(body, v) || always(rhs, v) && !uses(body, v),
        _ => uses(t, v),
    }
}

/// Whether `t` is there, or is found in little time and is no object.
fn is_still(t: &Term) -> bool {
    match &t.kind {
        Kind::Field { .. } | Kind::Access { .. } => true,
        Kind::App(f, args) => matches!(f.kind, Kind::Prim(p) if p.is_light() || p == Prim::ListLength) && args.iter().all(is_still),
        _ => t.is_atom(),
    }
}

/// Whether `t` uses `v`.
fn uses(t: &Term, v: Var) -> bool {
    let mut found = match t.kind {
        Kind::Var(w)
        | Kind::Field { of: w, .. }
        | Kind::Access { of: w, .. }
        | Kind::Update { of: w, .. }
        | Kind::Switch(w, _) => w == v,
        _ => false,
    };
    t.each_child(|x| found = found || uses(x, v));
    found
}

/// Makes every use of `v` in `t` one of `to`.
pub(crate) fn rename(t: &mut Term, v: Var, to: Var) {
    match &mut t.kind {
        Kind::Var(w)
        | Kind::Field { of: w, .. }
        | Kind::Access { of: w, .. }
        | Kind::Update { of: w, .. }
        | Kind::Switch(w, _)
            if *w == v =>
        {
            *w = to
        }
        _ => {}
    }
    t.each_child_mut(|x| rename(x, v, to));
}

/// Whether `t` uses record `v` other than for a field or to make another of it.
fn whole(t: &Term, v: Var) -> bool {
    let mut found = matches!(t.kind, Kind::Var(w) | Kind::Field { of: w, .. } | Kind::Switch(w, _) if w == v);
    t.each_child(|x| found = found || whole(x, v));
    found
}

/// Whether `t` jumps anywhere: copied, it would jump there from more than one place.
pub(crate) fn jumps_out(t: &Term) -> bool {
    let mut found = matches!(t.kind, Kind::Jump(..));
    t.each_child(|x| found = found || jumps_out(x));
    found
}

/// Whether evaluating `t` has no effect and ends, given which definitions' bodies do.
pub(crate) fn is_pure(t: &Term, pure: &IndexVec<DefId, Option<usize>>) -> bool {
    let head = match &t.kind {
        Kind::Fail | Kind::LetRec(..) => false,
        Kind::Lam(..) => return true,
        Kind::App(f, args) => match f.kind {
            // What it returns may have an effect when that is called.
            Kind::Global(d) => pure[d].is_some_and(|n| args.len() <= n),
            Kind::Prim(p) => p.info().pure && args.len() <= p.info().params.len(),
            _ => false,
        },
        _ => true,
    };
    let mut all = head;
    t.each_child(|x| all = all && is_pure(x, pure));
    all
}

/// Drops what is unused, uses first.
struct Tidy<'a> {
    pure: &'a IndexVec<DefId, Option<usize>>,
    /// How many times each variable is used in the code kept so far.
    uses: HashMap<Var, usize>,
    jumps: HashMap<Label, usize>,
    changed: bool,
}

impl Tidy<'_> {
    fn term(&mut self, t: &mut Term) {
        match &mut t.kind {
            Kind::Let(v, value, body) => {
                self.term(body);
                let v = *v;
                if !self.uses.contains_key(&v) && is_pure(value, self.pure) {
                    self.changed = true;
                    *t = std::mem::replace(&mut **body, nothing());
                    return;
                }
                self.term(value);
                if matches!(body.kind, Kind::Var(w) if w == v) {
                    self.changed = true;
                    *t = std::mem::replace(&mut **value, nothing());
                }
            }
            Kind::Join { label, rhs, body, .. } => {
                self.term(body);
                if !self.jumps.contains_key(label) {
                    self.changed = true;
                    *t = std::mem::replace(&mut **body, nothing());
                    return;
                }
                self.term(rhs);
            }
            kind => {
                match kind {
                    Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Access { of: v, .. } | Kind::Update { of: v, .. } | Kind::Switch(v, _) => {
                        *self.uses.entry(*v).or_default() += 1;
                    }
                    Kind::Jump(l, _) => *self.jumps.entry(*l).or_default() += 1,
                    _ => {}
                }
                t.each_child_mut(|x| self.term(x));
            }
        }
    }
}
