//! An element taken out of its list while it is changed. `List.set i (f x) xs`, where `x` was read of
//! `xs` at `i`, holds `x` twice while `f` runs, once in the list, so `f` would copy what it changes.
//! Nobody reads the list before it has the new element: it is given a hole in its place, which
//! leaves `f` with the only reference if no one else held the list. If someone did, the list is
//! copied then and not at the end.
//!
//! The same for a field: `{ r | x = … r.x … }` reads the fields it keeps when the new one is there, so
//! `r` holds the old one until then. Code without decisions reads them early by itself
//! ([`crate::early()`]); else they are read here first, and the record is made anew of them, in its
//! old place.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{NO_NAME, Symbol};
use nuni_core::{Core, DefId, Prim, Type};

use crate::look::All;
use crate::term::{Kind, Label, Program, Term, Var, deep};

/// `core`, a monomorphic program, and `roots` in it, with a hole for each element that is changed.
pub fn hollow(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let mut program = Program::new(core);
        let all = All::of(&program);
        for d in 0..program.defs.len() {
            let d = DefId(d as u32);
            let mut body = std::mem::replace(&mut program.defs[d].body, Term::new(Kind::Fail, core.defs[d].ty, Default::default()));
            fields(&mut program, &mut body);
            term(&mut program, &all, &mut body);
            program.defs[d].body = body;
        }
        (program.core(), roots.to_vec())
    })
}

/// Reads all fields of a record before what decides on a new one and looks at the old.
fn fields(program: &mut Program, t: &mut Term) {
    if let Some(of) = changed_after_choice(t) {
        let ty = program.type_of(of);
        let Type::Record(names, _) = &program.core.types[ty] else {
            unreachable!("a checked update")
        };
        let names = names.clone();
        let read: Vec<(Symbol, Var, Term)> = names
            .iter()
            .map(|&name| {
                let (_, field) = program.core.types.field(ty, name).expect("a field");
                (
                    name,
                    program.var(NO_NAME, field),
                    Term::new(Kind::Access { of, field: name }, field, t.span),
                )
            })
            .collect();
        apart(t, of, &read);
        for (_, x, value) in read.into_iter().rev() {
            let rest = std::mem::replace(t, Term::new(Kind::Fail, t.ty, t.span));
            *t = Term::new(Kind::Let(x, Box::new(value), Box::new(rest)), t.ty, t.span);
        }
    }
    t.each_child_mut(|x| fields(program, x));
}

/// The record that `t`, `let … in { r | … }`, changes, if there is a decision before that and `t` uses
/// `r` for nothing but its fields, one that is changed among them.
fn changed_after_choice(t: &Term) -> Option<Var> {
    let mut last = t;
    while let Kind::Let(_, _, body) = &last.kind {
        last = body;
    }
    let Kind::Update { of, fields } = &last.kind else { return None };
    let (mut whole, mut old, mut decides) = (0, false, false);
    each(t, &mut |x| match &x.kind {
        Kind::Access { of: v, field } if v == of => {
            old |= fields.iter().any(|(name, _)| name == field)
        }
        Kind::Let(v, ..) if v == of => whole += 2,
        Kind::Var(v) | Kind::Field { of: v, .. } | Kind::Update { of: v, .. } if v == of => {
            whole += 1
        }
        Kind::Switch(v, _) => {
            decides = true;
            whole += usize::from(v == of);
        }
        _ => {}
    });
    (whole == 1 && old && decides).then_some(*of)
}

fn each(t: &Term, f: &mut impl FnMut(&Term)) {
    f(t);
    t.each_child(|x| each(x, f));
}

/// `t` with the fields of `of` that were read before.
fn apart(t: &mut Term, of: Var, read: &[(Symbol, Var, Term)]) {
    t.each_child_mut(|x| apart(x, of, read));
    let span = t.span;
    match &mut t.kind {
        Kind::Access { of: v, field } if *v == of => {
            let (_, x, _) = read.iter().find(|(name, ..)| name == field).expect("a field");
            t.kind = Kind::Var(*x);
        }
        Kind::Update { of: v, fields } if *v == of => {
            let mut new = std::mem::take(fields);
            let all = read.iter().map(|(name, x, value)| {
                match new.iter().position(|(field, _)| field == name) {
                    Some(k) => new.swap_remove(k).1,
                    None => Term::new(Kind::Var(*x), value.ty, span),
                }
            });
            t.kind = Kind::Record(all.collect());
        }
        _ => {}
    }
}

fn term(program: &mut Program, all: &All, t: &mut Term) {
    t.each_child_mut(|x| term(program, all, x));
    if taken_out(program, all, t) {
        return;
    }
    let mut nth = 0;
    while let Some(x) = bind(program, t, nth) {
        if taken_out(program, all, t) {
            return;
        }
        unbind(t, x);
        nth += 1;
    }
}

/// Binds the element that `t`, `List.set i (f (List.get i xs)) xs` or `let y = f (List.get i xs) in …`,
/// reads where it uses it: the `nth` of those it reads so.
fn bind(program: &mut Program, t: &mut Term, mut nth: usize) -> Option<Var> {
    let value = match &mut t.kind {
        Kind::App(f, args) if matches!(f.kind, Kind::Prim(Prim::ListSet)) => args.get_mut(2)?,
        Kind::Let(_, value, _) => value,
        _ => return None,
    };
    let place = operand(value, &mut nth)?;
    let x = program.var(NO_NAME, place.ty);
    let var = Term::new(Kind::Var(x), place.ty, place.span);
    let read = std::mem::replace(place, var);
    let rest = std::mem::replace(t, Term::new(Kind::Fail, t.ty, t.span));
    *t = Term::new(Kind::Let(x, Box::new(read), Box::new(rest)), t.ty, t.span);
    Some(x)
}

/// The operand in `t` that is an element read, after `nth` others, if nothing goes before it but
/// what always ends: a read in an arm may be of an index that the list has only there.
fn operand<'a>(t: &'a mut Term, nth: &mut usize) -> Option<&'a mut Term> {
    let (Kind::App(_, xs) | Kind::Con(_, xs) | Kind::Record(xs)) = &mut t.kind else { return None };
    for x in xs {
        if read(x).is_some() {
            if *nth == 0 {
                return Some(x);
            }
            *nth -= 1;
        } else if !ends(x) {
            return operand(x, nth);
        }
    }
    None
}

fn ends(t: &Term) -> bool {
    match &t.kind {
        Kind::App(f, xs) => matches!(f.kind, Kind::Prim(p) if p.info().pure) && xs.iter().all(ends),
        Kind::Con(_, xs) | Kind::Record(xs) => xs.iter().all(ends),
        Kind::Let(_, value, body) => ends(value) && ends(body),
        Kind::Field { .. } | Kind::Access { .. } => true,
        _ => t.is_atom(),
    }
}

/// `t`, `let x = read in body`, as it was before [`bind`].
fn unbind(t: &mut Term, x: Var) {
    let Kind::Let(_, read, body) = std::mem::replace(&mut t.kind, Kind::Fail) else { unreachable!("bound") };
    *t = *body;
    let mut read = Some(*read);
    put_back(t, x, &mut read);
}

fn put_back(t: &mut Term, x: Var, read: &mut Option<Term>) {
    if matches!(t.kind, Kind::Var(v) if v == x)
        && let Some(read) = read.take()
    {
        *t = read;
    } else {
        t.each_child_mut(|t| put_back(t, x, read));
    }
}

/// Whether `t` binds an element that is changed, which now leaves a hole.
fn taken_out(program: &mut Program, all: &All, t: &mut Term) -> bool {
    let Kind::Let(x, read_, body) = &mut t.kind else { return false };
    let Some((list, at)) = read(read_) else { return false };
    if matches!(program.core.types[program.type_of(*x)], Type::Int | Type::Float | Type::Char) {
        return false;
    }
    leave_hole(program, all, *x, (list, at), read_, body)
}

/// Whether there is now a hole for `x`, read of `list` at `at` by `read`, in `t` or in those of its
/// arms that put another element there: one may give the list away as it is.
fn leave_hole(program: &mut Program, all: &All, x: Var, (list, at): (Var, At), read: &Term, t: &mut Term) -> bool {
    if !all.changed(t).contains(&x) {
        return false;
    }
    if (Way { list, at, labels: HashMap::default() }).of(t) == Ends::Filled {
        // let hollow = (list without x) in t
        let ty = program.type_of(list);
        let hollow = program.var(NO_NAME, ty);
        t.rename(list, hollow);
        let Kind::App(f, args) = &read.kind else { unreachable!("a read") };
        let mut f = f.clone();
        f.kind = Kind::Prim(Prim::ListHollow);
        let int = args[1].ty;
        f.ty = program.core.types.arrows(&[ty, int], ty);
        let made = Term::new(Kind::App(f, args.clone()), ty, read.span);
        let rest = std::mem::replace(t, Term::new(Kind::Fail, t.ty, t.span));
        *t = Term::new(Kind::Let(hollow, Box::new(made), Box::new(rest)), t.ty, t.span);
        return true;
    }
    let mut hole = |t: &mut Term| leave_hole(program, all, x, (list, at), read, t);
    match &mut t.kind {
        Kind::Let(_, _, body) => hole(body),
        Kind::Join { rhs, body, .. } => hole(rhs) | hole(body),
        Kind::Switch(_, arms) => arms.iter_mut().fold(false, |any, (_, arm)| hole(arm) | any),
        _ => false,
    }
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

/// What becomes of the list on the ways through some code.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ends {
    /// Nothing but that its length is asked for.
    Waits,
    /// On each way it gets another element at the index, or none in its place, and is not used after.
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
                    (Kind::Prim(Prim::ListWithout), [list, at]) if is_list(list) && At::of(at) == Some(self.at) => Ends::Filled,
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
