//! Whole lists at once: a function that only goes through a list and adds one for each element, as
//! `List.length` does, asks for the list's size instead, and one that only puts a list's elements
//! before another list, as `++` does, appends the two. Both then work a block at a time, and
//! appending can add to a list in place. It runs after [`crate::fuse()`], which has by then made
//! such a function part of the code that builds or reads the list, where it could.

use nuni_core::{CONS, Core, DefId, NIL, Prim, Test, Type, UnionId};

use crate::term::{Function, Kind, Program, Term, Var, deep};

/// `core`, a monomorphic program, and `roots` in it, its loops that count or append lists replaced.
pub fn whole(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let mut program = Program::new(core);
        for d in 0..program.defs.len() {
            let d = DefId(d as u32);
            let f = &program.defs[d];
            let (ty, span) = (f.body.ty, f.body.span);
            let counted = counted(d, f);
            // What is put before the other list is a list too, not some other union.
            let appended = || appended(d, f).filter(|&(a, b)| program.type_of(a) == program.type_of(b));
            let Some((list, other)) = counted.or_else(appended) else { continue };
            if !matches!(program.core.types[program.type_of(list)], Type::Union(UnionId::LIST, _)) {
                continue;
            }
            let var = |program: &Program, v: Var| Term::new(Kind::Var(v), program.type_of(v), span);
            let args = vec![var(&program, list), var(&program, other)];
            let mut call = |p: Prim, params: &[Var], args: Vec<Term>| {
                let function = Term::new(Kind::Prim(p), program.function_type(params, ty), span);
                Term::new(Kind::App(Box::new(function), args), ty, span)
            };
            program.defs[d].body = if counted.is_some() {
                let [list_value, total] = <[Term; 2]>::try_from(args).expect("two");
                let size = call(Prim::ListLength, &[list], vec![list_value]);
                call(Prim::Add, &[other, other], vec![total, size])
            } else {
                call(Prim::ListAppend, &[list, other], args)
            };
        }
        (program.core(), roots.to_vec())
    })
}

/// The parameters of `f`, which is `d`, that are the list and the count so far, if it is
/// `f total list = case list of [] -> total; _ :: rest -> f (total + 1) rest`.
fn counted(d: DefId, f: &Function) -> Option<(Var, Var)> {
    let Kind::Switch(list, arms) = &f.body.kind else { return None };
    let Kind::Var(total) = arm(arms, NIL)?.kind else { return None };
    let (lets, turn) = unlet(arm(arms, CONS)?);
    let one_more = |t: &Term| match &t.kind {
        Kind::App(p, args) if matches!(p.kind, Kind::Prim(Prim::Add)) => {
            let is = |a: &Term, b: &Term| {
                matches!(a.kind, Kind::Var(v) if v == total) && matches!(given(&lets, b).kind, Kind::Int(1))
            };
            is(&args[0], &args[1]) || is(&args[1], &args[0])
        }
        _ => false,
    };
    let rest = |t: &Term| matches!(t.kind, Kind::Field { of, tag: CONS, index: 1 } if of == *list);
    // Nothing else is done on the way.
    if !lets.iter().all(|(_, value)| one_more(value) || matches!(value.kind, Kind::Field { .. } | Kind::Int(_))) {
        return None;
    }
    let Kind::App(g, args) = &turn.kind else { return None };
    let again = matches!(g.kind, Kind::Global(g) if g == d) && args.len() == f.params.len();
    let same = f.params.iter().zip(args).all(|(&p, a)| {
        let a = given(&lets, a);
        match p {
            _ if p == total => one_more(a),
            _ if p == *list => rest(a),
            _ => matches!(a.kind, Kind::Var(v) if v == p),
        }
    });
    let params = f.params.contains(&total) && f.params.contains(list);
    (again && same && params).then_some((*list, total))
}

/// The parameters of `f`, which is `d`, that are the first list and the second, if it is
/// `f list end = case list of [] -> end; x :: rest -> x :: f rest end`.
fn appended(d: DefId, f: &Function) -> Option<(Var, Var)> {
    let Kind::Switch(list, arms) = &f.body.kind else { return None };
    let Kind::Var(end) = arm(arms, NIL)?.kind else { return None };
    let (lets, made) = unlet(arm(arms, CONS)?);
    // `True` has the tag of `::`, and no parts.
    let Kind::Con(CONS, parts) = &made.kind else { return None };
    let [first, more] = &parts[..] else { return None };
    let field = |t: &Term, i: u32| {
        matches!(given(&lets, t).kind, Kind::Field { of, tag: CONS, index } if of == *list && index == i)
    };
    let Kind::App(g, args) = &given(&lets, more).kind else { return None };
    let again = matches!(g.kind, Kind::Global(g) if g == d) && args.len() == 2 && f.params.len() == 2;
    let same = f.params.iter().zip(args).all(|(&p, a)| {
        if p == *list { field(a, 1) } else { p == end && matches!(a.kind, Kind::Var(v) if v == end) }
    });
    let plain = lets.iter().all(|(_, value)| matches!(value.kind, Kind::Field { .. } | Kind::App(..)));
    // The one call is that of the function itself.
    let calls = lets.iter().filter(|(_, value)| matches!(value.kind, Kind::App(..))).count();
    let alone = calls == usize::from(matches!(more.kind, Kind::Var(_)));
    let params = f.params.contains(list) && f.params.contains(&end);
    (again && same && plain && alone && params && field(first, 0)).then_some((*list, end))
}

/// The code for constructor `tag` among `arms`.
fn arm(arms: &[(Test, Term)], tag: u32) -> Option<&Term> {
    arms.iter().find(|(test, _)| !matches!(test, Test::Tag(k) if *k != tag)).map(|(_, x)| x)
}

/// What `t` binds before its value, and that.
fn unlet(mut t: &Term) -> (Vec<(Var, &Term)>, &Term) {
    let mut lets = Vec::new();
    while let Kind::Let(v, value, body) = &t.kind {
        lets.push((*v, &**value));
        t = body;
    }
    (lets, t)
}

/// `t`, or what it was given if it is one of `lets`.
fn given<'t>(lets: &[(Var, &'t Term)], t: &'t Term) -> &'t Term {
    match t.kind {
        Kind::Var(v) => lets.iter().find(|&&(x, _)| x == v).map_or(t, |&(_, value)| value),
        _ => t,
    }
}
