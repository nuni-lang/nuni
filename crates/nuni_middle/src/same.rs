//! What is known by one name is not worked out again. `List.get i xs` asks whether `xs` has an `i`th
//! element, and `List.set i x xs` where there is one asks once more: with one name for the answer
//! it is known, also in the arm for all other answers. Only small operations that give a number or a
//! decision, as their name is kept while it may be asked for.

use nuni_core::{Core, DefId, Prim, Test, Type};

use crate::term::{Kind, Program, Term, Var, deep};

/// The most nodes of what gets one name, and how many names are looked through.
const SMALL: usize = 12;
const FAR: usize = 48;

/// `core`, a monomorphic program, and `roots` in it, with one name for each result.
pub fn same(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    deep(|| {
        let mut program = Program::new(core);
        for d in 0..program.defs.len() {
            let d = DefId(d as u32);
            let mut body = std::mem::replace(&mut program.defs[d].body, Term::new(Kind::Fail, core.defs[d].ty, Default::default()));
            (Known { program: &program, names: Vec::new(), tags: Vec::new() }).term(&mut body);
            program.defs[d].body = body;
        }
        (program.core(), roots.to_vec())
    })
}

/// What is known where a term is evaluated.
struct Known<'a> {
    program: &'a Program,
    /// The results that have a name.
    names: Vec<(Term, Var)>,
    /// Variables that have a tag, or have not.
    tags: Vec<(Var, u32, bool)>,
}

impl Known<'_> {
    /// [`Known::term`], of a part of which nothing is known after it.
    fn part(&mut self, t: &mut Term) {
        let (names, tags) = (self.names.len(), self.tags.len());
        self.term(t);
        self.names.truncate(names);
        self.tags.truncate(tags);
    }

    fn term(&mut self, t: &mut Term) {
        match &mut t.kind {
            Kind::Let(v, value, body) => {
                self.part(value);
                let v = *v;
                if is_answer(self.program, value, v) {
                    match self.names.iter().rev().take(FAR).find(|(x, _)| equal(x, value)) {
                        Some(&(_, w)) => {
                            value.kind = Kind::Var(w);
                            body.rename(v, w);
                        }
                        None => self.names.push(((**value).clone(), v)),
                    }
                }
                self.term(body);
            }
            Kind::Switch(v, arms) => {
                let v = *v;
                let mut left = (0..arms.len()).filter(|&k| !self.excludes(v, arms[k].0));
                if let Some(k) = left.next()
                    && (left.next().is_none() || self.decides(v, arms[k].0))
                {
                    *t = arms.swap_remove(k).1;
                    return self.term(t);
                }
                let mut others = Vec::new();
                for (test, x) in arms {
                    let tags = self.tags.len();
                    match *test {
                        Test::Tag(k) => {
                            self.tags.push((v, k, true));
                            others.push((v, k, false));
                        }
                        _ => self.tags.extend_from_slice(&others),
                    }
                    self.part(x);
                    self.tags.truncate(tags);
                }
            }
            _ => t.each_child_mut(|x| self.part(x)),
        }
    }

    /// Whether `v` is known not to pass `test`.
    fn excludes(&self, v: Var, test: Test) -> bool {
        let Test::Tag(k) = test else { return false };
        self.tags.iter().any(|&(w, tag, has)| w == v && has != (tag == k))
    }

    /// Whether `v`, of which nothing is known against `test`, is known to pass it.
    fn decides(&self, v: Var, test: Test) -> bool {
        match test {
            Test::Tag(k) => self.tags.contains(&(v, k, true)),
            _ => matches!(test, Test::Default),
        }
    }
}

/// Whether `t`, bound to `v`, is worth a name: small, without an effect, and with a result that keeps
/// nothing alive.
fn is_answer(program: &Program, t: &Term, v: Var) -> bool {
    let types = &program.core.types;
    let scalar = match &types[program.type_of(v)] {
        Type::Int | Type::Float | Type::Char => true,
        Type::Union(u, _) => program.core.unions[*u].ctors.iter().all(Vec::is_empty),
        _ => false,
    };
    scalar && !t.is_atom() && t.fits(SMALL) && is_known(t)
}

/// Whether `t` is made of light operations on variables and constants.
fn is_known(t: &Term) -> bool {
    match &t.kind {
        Kind::Var(_) | Kind::Int(_) | Kind::Float(_) | Kind::Char(_) => true,
        Kind::App(f, xs) => {
            matches!(f.kind, Kind::Prim(p) if (p.is_light() || p == Prim::ListLength) && p.info().params.len() == xs.len())
                && xs.iter().all(is_known)
        }
        _ => false,
    }
}

fn equal(a: &Term, b: &Term) -> bool {
    match (&a.kind, &b.kind) {
        (Kind::Var(x), Kind::Var(y)) => x == y,
        (Kind::Int(x), Kind::Int(y)) => x == y,
        (Kind::Float(x), Kind::Float(y)) => x == y,
        (Kind::Char(x), Kind::Char(y)) => x == y,
        (Kind::Prim(x), Kind::Prim(y)) => x == y,
        (Kind::App(f, xs), Kind::App(g, ys)) => {
            equal(f, g) && xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| equal(x, y))
        }
        _ => false,
    }
}
