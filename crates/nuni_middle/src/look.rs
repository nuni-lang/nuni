//! Looks at a value before something that may change it. `f (List.set i x xs) (List.get i xs)` looks
//! at `xs` after `List.set` was given it: the list is held until then, so it would be copied. The same
//! for what a `let` binds. What comes later but only looks, has no effect and ends goes first, with
//! what it needs, if the two share nothing that either of them uses up.
//!
//! [`crate::early()`] does this for the reads of an object's fields, of lowered code; what has
//! decisions in it, as `List.get` does, is blocks there, and one piece here.

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{IndexVec, NO_NAME};
use nuni_core::{Core, DefId, Type};

use crate::simplify::{is_pure, jumps_out, peel, wrap};
use crate::term::{Kind, Program, Term, Var, deep};

/// The most nodes of what is moved, and of what it is moved over.
const SMALL: usize = 100;
const LARGE: usize = 1000;
/// The most bindings something is moved over at once.
const FAR: usize = 16;

/// How a variable is used, together: looked at, kept in something new or given back, and given to
/// what may change it.
pub(crate) type Uses = u8;
const LOOKED: Uses = 1;
const KEPT: Uses = 2;
const GIVEN: Uses = 4;

/// `core`, a monomorphic program, and `roots` in it, each look moved before a change.
pub fn look(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let mut program = Program::new(core);
        let all = All::of(&program);
        for d in 0..program.defs.len() {
            let d = DefId(d as u32);
            let mut body = std::mem::replace(&mut program.defs[d].body, Term::new(Kind::Fail, core.defs[d].ty, Default::default()));
            all.term(&mut program, &mut body);
            program.defs[d].body = body;
        }
        (program.core(), roots.to_vec())
    })
}

/// What is known of all definitions.
pub(crate) struct All {
    /// Whether each only looks at each of its parameters.
    looks: IndexVec<DefId, Vec<bool>>,
    /// Whether each may change each of its parameters, or a part of it.
    changes: IndexVec<DefId, Vec<bool>>,
    /// Those that end and have no effect, by how many arguments they take.
    pure: IndexVec<DefId, Option<usize>>,
}

/// Something evaluated after something else: bound to a variable, or an operand yet to be.
struct Later {
    var: Var,
    value: Term,
}

impl All {
    pub(crate) fn of(program: &Program) -> All {
        let mut all = All { looks: IndexVec::new(), changes: IndexVec::new(), pure: IndexVec::new() };
        all.learn(program);
        all
    }

    fn learn(&mut self, program: &Program) {
        self.looks = program.defs.iter().map(|f| vec![true; f.params.len()]).collect();
        self.pure = program.defs.iter().map(|_| None).collect();
        loop {
            let mut same = true;
            for (d, f) in program.defs.iter_enumerated() {
                if self.pure[d].is_none() && is_pure(&f.body, &self.pure) {
                    self.pure[d] = Some(f.params.len());
                    same = false;
                }
                if self.looks[d].contains(&true) {
                    let uses = self.uses(&f.body);
                    for (k, p) in f.params.iter().enumerate() {
                        if self.looks[d][k] && uses.get(p).is_some_and(|&u| u != LOOKED) {
                            self.looks[d][k] = false;
                            same = false;
                        }
                    }
                }
            }
            if same {
                break;
            }
        }
        self.changes = self.looks.iter().map(|looks| looks.iter().map(|looks| !looks).collect()).collect();
        loop {
            let mut same = true;
            for (d, f) in program.defs.iter_enumerated() {
                if self.changes[d].contains(&false) {
                    let changed = self.changed(&f.body);
                    for (k, p) in f.params.iter().enumerate() {
                        if !self.changes[d][k] && changed.contains(p) {
                            self.changes[d][k] = true;
                            same = false;
                        }
                    }
                }
            }
            if same {
                return;
            }
        }
    }

    /// The variables that `t` may change, or give to what may, or that have a part it does that to.
    pub(crate) fn changed(&self, t: &Term) -> HashSet<Var> {
        let (mut wholes, mut changed) = (HashMap::default(), HashSet::default());
        self.find_changed(t, &mut wholes, &mut changed);
        changed
    }

    /// `wholes`: what each variable bound to a part, or to all, of another is of.
    fn find_changed(&self, t: &Term, wholes: &mut HashMap<Var, Var>, changed: &mut HashSet<Var>) {
        let part = |t: &Term| match t.kind {
            Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Access { of: v, .. } => Some(v),
            _ => None,
        };
        let mut change = |v: Option<Var>, wholes: &HashMap<Var, Var>| {
            let mut next = v;
            while let Some(v) = next {
                changed.insert(v);
                next = wholes.get(&v).copied();
            }
        };
        match &t.kind {
            Kind::Let(v, value, _) => {
                if let Some(of) = part(value) {
                    wholes.insert(*v, of);
                }
            }
            Kind::Update { of, .. } => change(Some(*of), wholes),
            Kind::App(f, args) => {
                for (k, a) in args.iter().enumerate() {
                    let changes = match f.kind {
                        Kind::Prim(p) => k == 0 && (!p.info().pure || p.consumes()),
                        Kind::Global(d) => self.changes[d].get(k) != Some(&false),
                        _ => true,
                    };
                    if changes {
                        // Also in something new, as `f (Just x)` gives it.
                        each_operand(a, &mut |a| change(part(a), wholes));
                    }
                }
            }
            _ => {}
        }
        t.each_child(|x| self.find_changed(x, wholes, changed));
    }

    /// How `t` uses each variable.
    pub(crate) fn uses(&self, t: &Term) -> HashMap<Var, Uses> {
        let mut uses = HashMap::default();
        self.walk(t, &mut uses);
        uses
    }

    fn walk(&self, t: &Term, uses: &mut HashMap<Var, Uses>) {
        let mut mark = |v: Var, how: Uses| *uses.entry(v).or_default() |= how;
        match &t.kind {
            Kind::Var(v) => mark(*v, KEPT),
            Kind::Field { of, .. } | Kind::Access { of, .. } | Kind::Switch(of, _) => mark(*of, LOOKED),
            Kind::Update { of, .. } => mark(*of, KEPT),
            Kind::App(f, args) => {
                for (k, a) in args.iter().enumerate() {
                    let Kind::Var(v) = a.kind else {
                        self.walk(a, uses);
                        continue;
                    };
                    let how = match f.kind {
                        Kind::Prim(p) if p.info().pure && !p.consumes() => LOOKED,
                        // What is added to a list, or put in it, stays as it is.
                        Kind::Prim(_) if k > 0 => KEPT,
                        Kind::Global(d) if self.looks[d].get(k) == Some(&true) => LOOKED,
                        _ => GIVEN,
                    };
                    *uses.entry(v).or_default() |= how;
                }
                return self.walk(f, uses);
            }
            _ => {}
        }
        t.each_child(|x| self.walk(x, uses));
    }

    fn term(&self, program: &mut Program, t: &mut Term) {
        t.each_child_mut(|x| self.term(program, x));
        if let Kind::Let(..) = t.kind {
            self.bound(program, t);
        } else if operands(t).is_some_and(|xs| xs.iter().filter(|x| !x.is_atom()).count() > 1) {
            self.operands(program, t);
        }
    }

    /// Whether `later` may go before `first`, and before `between`, which are left where they are.
    fn may_pass(&self, program: &Program, first: &HashMap<Var, Uses>, later: &HashMap<Var, Uses>) -> bool {
        later.iter().all(|(v, &how)| how == LOOKED || is_plain(program, *v) || !first.contains_key(v))
    }

    /// Whether `first` may change what `later` looks at.
    fn gains(&self, program: &Program, first: &HashMap<Var, Uses>, later: &HashMap<Var, Uses>) -> bool {
        later.iter().any(|(v, &how)| {
            how == LOOKED && first.get(v).is_some_and(|&how| how & GIVEN != 0) && !is_plain(program, *v)
        })
    }

    fn moves(&self, t: &Term) -> bool {
        t.fits(SMALL) && is_pure(t, &self.pure) && !jumps_out(t)
    }

    /// Binds the operands of `t` that go before an earlier one.
    fn operands(&self, program: &mut Program, t: &mut Term) {
        let xs = operands(t).expect("asked for");
        let mut before: Vec<HashMap<Var, Uses>> = Vec::new();
        let mut early = Vec::new();
        for (k, x) in xs.iter().enumerate() {
            if !x.fits(LARGE) {
                break;
            }
            let uses = self.uses(x);
            if !x.is_atom()
                && before.iter().any(|b| self.gains(program, b, &uses))
                && before.iter().all(|b| self.may_pass(program, b, &uses))
                && self.moves(x)
            {
                early.push(k);
            } else {
                before.push(uses);
            }
        }
        if early.is_empty() {
            return;
        }
        let mut lets = Vec::new();
        let xs = operands_mut(t).expect("asked for");
        let mut xs: Vec<&mut Term> = xs.collect();
        for k in early {
            lets.push(taken(program, xs[k]));
        }
        drop(xs);
        rewrap(t, lets);
    }

    /// `let x = value in body`: what `body` begins with goes before it, if it looks at what
    /// `value` is given.
    fn bound(&self, program: &mut Program, t: &mut Term) {
        let Kind::Let(x, value, _) = &t.kind else { return };
        let (x, uses) = match value.fits(LARGE) {
            true => (*x, self.uses(value)),
            false => return,
        };
        if !uses.iter().any(|(&v, &how)| how & GIVEN != 0 && !is_plain(program, v)) {
            return;
        }
        let Kind::Let(_, _, body) = &mut t.kind else { return };
        // What comes after it, bound first and then as operands.
        let mut lets = Vec::new();
        let mut tail = peel(std::mem::replace(&mut **body, Term::new(Kind::Fail, t.ty, t.span)), &mut lets);
        let bound = lets.len();
        let mut later: Vec<Later> = lets.into_iter().map(|(var, value)| Later { var, value }).collect();
        if later.len() < FAR
            && let Some(xs) = operands_mut(&mut tail)
        {
            for x in xs.filter(|x| !x.is_atom()) {
                let (var, value) = taken(program, x);
                later.push(Later { var, value });
            }
        }
        let early = self.early(program, x, &uses, &later);
        // The operands left are put back, in their places.
        let mut back = HashMap::default();
        let (mut first, mut rest) = (Vec::new(), Vec::new());
        for (k, Later { var, value }) in later.into_iter().enumerate() {
            if early.contains(&k) {
                first.push((var, value));
            } else if k < bound {
                rest.push((var, value));
            } else {
                back.insert(var, value);
            }
        }
        if let Some(xs) = operands_mut(&mut tail) {
            for x in xs {
                if let Kind::Var(v) = x.kind
                    && let Some(value) = back.remove(&v)
                {
                    *x = value;
                }
            }
        }
        **body = wrap(rest, tail);
        rewrap(t, first);
    }

    /// Which of `later` go before `x`, whose value uses what `uses` says.
    fn early(&self, program: &Program, x: Var, uses: &HashMap<Var, Uses>, later: &[Later]) -> Vec<usize> {
        let mut early: Vec<usize> = Vec::new();
        let mut known: Vec<HashMap<Var, Uses>> = Vec::new();
        for (k, l) in later.iter().take(FAR).enumerate() {
            let fits = l.value.fits(LARGE);
            known.push(if fits { self.uses(&l.value) } else { HashMap::default() });
            if !fits {
                break;
            }
            if !self.gains(program, uses, &known[k]) {
                continue;
            }
            // It and what it needs.
            let mut needs = vec![k];
            let mut at = 0;
            while at < needs.len() {
                let of = &known[needs[at]];
                let more = (0..k).filter(|i| of.contains_key(&later[*i].var) && !needs.contains(i) && !early.contains(i));
                let more: Vec<usize> = more.collect();
                needs.extend(more);
                at += 1;
            }
            let may = needs.iter().all(|&i| {
                let stays = (0..i).filter(|j| !needs.contains(j) && !early.contains(j)).map(|j| &known[j]);
                !known[i].contains_key(&x)
                    && self.moves(&later[i].value)
                    && std::iter::once(uses).chain(stays).all(|b| self.may_pass(program, b, &known[i]))
            });
            if may {
                early.extend(needs);
            }
        }
        early
    }
}

/// Whether `v` holds nothing that could be changed in place.
fn is_plain(program: &Program, v: Var) -> bool {
    matches!(program.core.types[program.type_of(v)], Type::Int | Type::Float | Type::Char)
}

/// `t`, or what it is made of.
fn each_operand(t: &Term, f: &mut impl FnMut(&Term)) {
    match &t.kind {
        Kind::Con(_, xs) | Kind::Record(xs) => xs.iter().for_each(|x| each_operand(x, f)),
        _ => f(t),
    }
}

/// What is evaluated for `t`, in order, before it is made or called.
fn operands(t: &Term) -> Option<Vec<&Term>> {
    match &t.kind {
        Kind::App(f, xs) if f.is_atom() => Some(xs.iter().collect()),
        Kind::Con(_, xs) | Kind::Record(xs) | Kind::Jump(_, xs) => Some(xs.iter().collect()),
        Kind::Update { fields, .. } => Some(fields.iter().map(|(_, x)| x).collect()),
        _ => None,
    }
}

fn operands_mut(t: &mut Term) -> Option<Box<dyn Iterator<Item = &mut Term> + '_>> {
    match &mut t.kind {
        Kind::App(f, xs) if f.is_atom() => Some(Box::new(xs.iter_mut())),
        Kind::Con(_, xs) | Kind::Record(xs) | Kind::Jump(_, xs) => Some(Box::new(xs.iter_mut())),
        Kind::Update { fields, .. } => Some(Box::new(fields.iter_mut().map(|(_, x)| x))),
        _ => None,
    }
}

/// `x`, with a new variable in its place.
fn taken(program: &mut Program, x: &mut Term) -> (Var, Term) {
    let var = program.var(NO_NAME, x.ty);
    let there = Term::new(Kind::Var(var), x.ty, x.span);
    (var, std::mem::replace(x, there))
}

/// `t` after `lets`.
fn rewrap(t: &mut Term, lets: Vec<(Var, Term)>) {
    let body = std::mem::replace(t, Term::new(Kind::Fail, t.ty, t.span));
    *t = wrap(lets, body);
}
