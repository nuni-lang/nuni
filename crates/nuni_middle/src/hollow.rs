//! An element taken out of its list while it is changed. `List.set i (f x) xs`, where `x` was read of
//! `xs` at `i`, holds `x` twice while `f` runs, once in the list, so `f` would copy what it changes.
//! Nobody reads the list before it has the new element: it is given a hole in its place, which
//! leaves `f` with the only reference if no one else held the list. If someone did, the list is
//! copied then and not at the end.

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::NO_NAME;
use nuni_core::{Core, DefId, Prim, Type};

use crate::look::{All, GIVEN};
use crate::term::{Kind, Label, Program, Term, Var, deep};

/// `core`, a monomorphic program, and `roots` in it, with a hole for each element that is changed.
pub fn hollow(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let mut program = Program::new(core);
        let all = All::of(&program);
        for d in 0..program.defs.len() {
            let d = DefId(d as u32);
            let mut body = std::mem::replace(&mut program.defs[d].body, Term::new(Kind::Fail, core.defs[d].ty, Default::default()));
            term(&mut program, &all, &mut body);
            program.defs[d].body = body;
        }
        (program.core(), roots.to_vec())
    })
}

fn term(program: &mut Program, all: &All, t: &mut Term) {
    t.each_child_mut(|x| term(program, all, x));
    let Kind::Let(x, value, body) = &mut t.kind else { return };
    let Some((list, at)) = read(value) else { return };
    if matches!(program.core.types[program.type_of(*x)], Type::Int | Type::Float | Type::Char)
        || (Way { list, at, labels: HashMap::default() }).of(body) != Ends::Filled
        || !is_given(all, *x, body)
    {
        return;
    }
    // let x = at list i in let hollow = (list without x) in body
    let ty = program.type_of(list);
    let hollow = program.var(NO_NAME, ty);
    body.rename(list, hollow);
    let Kind::App(f, args) = &value.kind else { unreachable!("a read") };
    let mut f = f.clone();
    f.kind = Kind::Prim(Prim::ListHollow);
    let int = args[1].ty;
    f.ty = program.core.types.arrows(&[ty, int], ty);
    let made = Term::new(Kind::App(f, args.clone()), ty, value.span);
    let rest = std::mem::replace(&mut **body, Term::new(Kind::Fail, t.ty, t.span));
    **body = Term::new(Kind::Let(hollow, Box::new(made), Box::new(rest)), t.ty, t.span);
}

/// The list and the index `t` reads an element at.
fn read(t: &Term) -> Option<(Var, At)> {
    let Kind::App(f, args) = &t.kind else { return None };
    let (Kind::Prim(Prim::ListGet), [list, at]) = (&f.kind, &args[..]) else { return None };
    let Kind::Var(list) = list.kind else { return None };
    Some((list, At::of(at)?))
}

/// An index that is the same wherever it stands.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Var(Var),
    Int(i64),
}

impl At {
    fn of(t: &Term) -> Option<At> {
        match t.kind {
            Kind::Var(v) => Some(At::Var(v)),
            Kind::Int(n) => Some(At::Int(n)),
            _ => None,
        }
    }
}

/// Whether `x`, or a part of it, is given in `t` to what may change it.
fn is_given(all: &All, x: Var, t: &Term) -> bool {
    let mut parts: HashSet<Var> = [x].into_iter().collect();
    parts_of(t, &mut parts);
    let uses = all.uses(t);
    parts.iter().any(|p| uses.get(p).is_some_and(|&how| how & GIVEN != 0))
}

/// Adds to `parts` the variables `t` binds to a part of one of them.
fn parts_of(t: &Term, parts: &mut HashSet<Var>) {
    if let Kind::Let(v, value, _) = &t.kind
        && let Kind::Field { of, .. } | Kind::Access { of, .. } | Kind::Var(of) = value.kind
        && parts.contains(&of)
    {
        parts.insert(*v);
    }
    t.each_child(|x| parts_of(x, parts));
}

/// What becomes of the list on the ways through some code.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ends {
    /// Nothing but that its length is asked for.
    Waits,
    /// On each way it gets another element at the index, and is not used after.
    Filled,
    /// Something else.
    Used,
}

impl Ends {
    /// After this, `next`.
    fn then(self, next: impl FnOnce() -> Ends) -> Ends {
        match self {
            Ends::Waits => next(),
            Ends::Filled if next() == Ends::Waits => Ends::Filled,
            _ => Ends::Used,
        }
    }
}

struct Way {
    list: Var,
    at: At,
    /// What becomes of it from each join point on.
    labels: HashMap<Label, Ends>,
}

impl Way {
    fn of(&mut self, t: &Term) -> Ends {
        match &t.kind {
            Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Access { of: v, .. } if *v == self.list => Ends::Used,
            Kind::App(f, args) => {
                let is_list = |a: &Term| matches!(a.kind, Kind::Var(v) if v == self.list);
                match (&f.kind, &args[..]) {
                    (Kind::Prim(Prim::ListLength), [list]) if is_list(list) => Ends::Waits,
                    (Kind::Prim(Prim::ListSet), [list, at, value]) if is_list(list) && At::of(at) == Some(self.at) => {
                        if self.of(value) == Ends::Waits { Ends::Filled } else { Ends::Used }
                    }
                    _ => {
                        let first = self.of(f);
                        self.all(first, args)
                    }
                }
            }
            Kind::Con(_, xs) | Kind::Record(xs) => self.all(Ends::Waits, xs),
            Kind::Update { of, fields } => {
                let first = if *of == self.list { Ends::Used } else { Ends::Waits };
                fields.iter().fold(first, |ends, (_, x)| ends.then(|| self.of(x)))
            }
            Kind::Jump(label, xs) => {
                let first = self.all(Ends::Waits, xs);
                let on = self.labels.get(label).copied().unwrap_or(Ends::Used);
                first.then(|| on)
            }
            Kind::Let(_, value, body) => self.of(value).then(|| self.of(body)),
            Kind::Switch(_, arms) => {
                let mut arms = arms.iter().filter(|(_, x)| !matches!(x.kind, Kind::Fail)).map(|(_, x)| self.of(x));
                let first = arms.next().unwrap_or(Ends::Used);
                if arms.all(|x| x == first) { first } else { Ends::Used }
            }
            Kind::Join { label, rhs, body, .. } => {
                let on = self.of(rhs);
                self.labels.insert(*label, on);
                self.of(body)
            }
            Kind::Lam(..) | Kind::LetRec(..) => {
                if t.free_vars().contains(&self.list) { Ends::Used } else { Ends::Waits }
            }
            _ => Ends::Waits,
        }
    }

    fn all(&mut self, first: Ends, xs: &[Term]) -> Ends {
        xs.iter().fold(first, |ends, x| ends.then(|| self.of(x)))
    }
}
