//! The `types` generator: one module over a union `U`, a record alias `R` and the prelude's
//! `Int`, `String`, `Bool`, `List Int` and `Maybe String`. Every expression is generated at a
//! type, so a program is well typed unless it carries the one planted error: an operand of
//! another type where an operator or constructor needs one (`e + "x"`, `A "x"`), which no
//! context can make well typed. Binders are fresh (Elm forbids shadowing); `if`, `case` and
//! `let` start on their own line, so the layout is always Elm's.

use nuni_base::rng::SplitMix64;

use super::{Program, fresh};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Int,
    Str,
    Bool,
    IntList,
    MaybeStr,
    R,
    U,
}

impl Ty {
    const ALL: [Ty; 7] = [Ty::Int, Ty::Str, Ty::Bool, Ty::IntList, Ty::MaybeStr, Ty::R, Ty::U];

    fn text(self) -> &'static str {
        match self {
            Ty::Int => "Int",
            Ty::Str => "String",
            Ty::Bool => "Bool",
            Ty::IntList => "List Int",
            Ty::MaybeStr => "Maybe String",
            Ty::R => "R",
            Ty::U => "U",
        }
    }
}

const HEAD: &str = "module Main exposing (..)\n\n\ntype U\n    = A Int\n    | B String\n    | C\n\n\ntype alias R =\n    { a : Int\n    , b : String\n    }\n";

/// A program; with `plant`, one planted error at a node drawn among the first ones.
pub(super) fn program(rng: &mut SplitMix64, plant: bool) -> Program {
    let mut g = Gen { rng, names: 0, vars: Vec::new(), funs: Vec::new(), plant: None };
    if plant {
        g.plant = Some(g.rng.below(24));
    }
    let mut text = HEAD.to_owned();
    for _ in 0..3 + g.rng.below(5) {
        text.push_str("\n\n");
        text.push_str(&g.definition());
    }
    Program { modules: vec![("Main.elm".into(), text)] }
}

struct Gen<'r> {
    rng: &'r mut SplitMix64,
    names: usize,
    /// The values in scope, with their types.
    vars: Vec<(String, Ty)>,
    /// The top-level functions defined so far: name, parameter types, result.
    funs: Vec<(String, Vec<Ty>, Ty)>,
    /// How many expression nodes remain before the planted error, if one is planted.
    plant: Option<usize>,
}

impl Gen<'_> {
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.rng.below(xs.len())]
    }

    fn ty(&mut self) -> Ty {
        self.pick(&Ty::ALL)
    }

    /// A top-level definition, annotated or not, of up to two parameters.
    fn definition(&mut self) -> String {
        let result = self.ty();
        let params: Vec<(String, Ty)> =
            (0..self.rng.below(3)).map(|_| (fresh("p", &mut self.names), self.ty())).collect();
        let name = fresh("v", &mut self.names);
        let mut out = String::new();
        if self.rng.below(2) == 0 {
            let mut sig: Vec<&str> = params.iter().map(|(_, t)| t.text()).collect();
            sig.push(result.text());
            out.push_str(&format!("{name} : {}\n", sig.join(" -> ")));
        }
        out.push_str(&name);
        for (p, _) in &params {
            out.push(' ');
            out.push_str(p);
        }
        out.push_str(" =\n    ");
        let scope = self.vars.len();
        self.vars.extend(params.iter().cloned());
        out.push_str(&self.block(result, 4));
        out.push('\n');
        self.vars.truncate(scope);
        if params.is_empty() {
            self.vars.push((name, result));
        } else {
            self.funs.push((name, params.into_iter().map(|(_, t)| t).collect(), result));
        }
        out
    }

    /// An expression of `ty` starting a line at column `ind`: `if`, `case` and `let` here
    /// only, nested at most three deep (each is one level more indented).
    fn block(&mut self, ty: Ty, ind: usize) -> String {
        let pad = " ".repeat(ind);
        let inner = " ".repeat(ind + 4);
        let form = if ind >= 16 { 7 } else { self.rng.below(8) };
        match form {
            0 => {
                let c = self.simple(Ty::Bool, 0);
                let (t, e) = (self.block(ty, ind + 4), self.block(ty, ind + 4));
                format!("if {c} then\n{inner}{t}\n\n{pad}else\n{inner}{e}")
            }
            1 => {
                let u = self.simple(Ty::U, 0);
                let (n, s) = (fresh("n", &mut self.names), fresh("s", &mut self.names));
                let a = self.with(&n, Ty::Int, |g| g.block(ty, ind + 8));
                let b = self.with(&s, Ty::Str, |g| g.block(ty, ind + 8));
                let c = self.block(ty, ind + 8);
                format!(
                    "case {u} of\n{inner}A {n} ->\n{inner}    {a}\n\n{inner}B {s} ->\n{inner}    {b}\n\n{inner}C ->\n{inner}    {c}"
                )
            }
            2 => {
                let m = self.simple(Ty::MaybeStr, 0);
                let x = fresh("x", &mut self.names);
                let j = self.with(&x, Ty::Str, |g| g.block(ty, ind + 8));
                let n = self.block(ty, ind + 8);
                format!(
                    "case {m} of\n{inner}Just {x} ->\n{inner}    {j}\n\n{inner}Nothing ->\n{inner}    {n}"
                )
            }
            3 => {
                let (x, xt) = (fresh("l", &mut self.names), self.ty());
                let value = self.block(xt, ind + 8);
                let body = self.with(&x, xt, |g| g.block(ty, ind));
                format!("let\n{inner}{x} =\n{inner}    {value}\n{pad}in\n{pad}{body}")
            }
            _ => self.simple(ty, 0),
        }
    }

    /// `f` with `name : ty` in scope.
    fn with(&mut self, name: &str, ty: Ty, f: impl FnOnce(&mut Self) -> String) -> String {
        self.vars.push((name.to_owned(), ty));
        let out = f(self);
        self.vars.pop();
        out
    }

    /// A one-line expression of `ty`; compound ones are parenthesized.
    fn simple(&mut self, ty: Ty, depth: usize) -> String {
        if let Some(k) = self.plant {
            // Cleared first: the planted form's own operand is generated normally.
            self.plant = None;
            if k == 0 {
                match self.wrong(ty, depth) {
                    Some(wrong) => return wrong,
                    None => self.plant = Some(0),
                }
            } else {
                self.plant = Some(k - 1);
            }
        }
        let vars: Vec<String> =
            self.vars.iter().filter(|(_, t)| *t == ty).map(|(n, _)| n.clone()).collect();
        let funs: Vec<(String, Vec<Ty>)> = self
            .funs
            .iter()
            .filter(|(_, _, t)| *t == ty)
            .map(|(n, ps, _)| (n.clone(), ps.clone()))
            .collect();
        let leaf = depth >= 2 || self.rng.below(3) == 0;
        if !vars.is_empty() && self.rng.below(3) == 0 {
            return vars[self.rng.below(vars.len())].clone();
        }
        if !leaf && !funs.is_empty() && self.rng.below(3) == 0 {
            let (f, ps) = &funs[self.rng.below(funs.len())];
            let args: Vec<String> = ps.iter().map(|&p| self.simple(p, depth + 1)).collect();
            return format!("({f} {})", args.join(" "));
        }
        let d = depth + 1;
        match ty {
            Ty::Int if leaf => self.rng.below(100).to_string(),
            Ty::Int => match self.rng.below(4) {
                0 => format!("({} + {})", self.simple(Ty::Int, d), self.simple(Ty::Int, d)),
                1 => format!("(String.length {})", self.simple(Ty::Str, d)),
                2 => format!("(List.length {})", self.simple(Ty::IntList, d)),
                _ => format!("({}).a", self.simple(Ty::R, d)),
            },
            Ty::Str if leaf => format!("\"s{}\"", self.rng.below(100)),
            Ty::Str => match self.rng.below(3) {
                0 => format!("({} ++ {})", self.simple(Ty::Str, d), self.simple(Ty::Str, d)),
                1 => format!("(String.fromInt {})", self.simple(Ty::Int, d)),
                _ => format!("({}).b", self.simple(Ty::R, d)),
            },
            Ty::Bool if leaf => self.pick(&["True", "False"]).to_owned(),
            Ty::Bool => match self.rng.below(4) {
                0 => format!("({} == {})", self.simple(Ty::Int, d), self.simple(Ty::Int, d)),
                1 => format!("({} < {})", self.simple(Ty::Int, d), self.simple(Ty::Int, d)),
                2 => format!("(not {})", self.simple(Ty::Bool, d)),
                _ => format!("({} && {})", self.simple(Ty::Bool, d), self.simple(Ty::Bool, d)),
            },
            Ty::IntList if leaf => "[]".to_owned(),
            Ty::IntList => match self.rng.below(3) {
                0 => format!("[ {}, {} ]", self.simple(Ty::Int, d), self.simple(Ty::Int, d)),
                1 => format!("({} :: {})", self.simple(Ty::Int, d), self.simple(Ty::IntList, d)),
                _ => {
                    let x = fresh("e", &mut self.names);
                    let body = self.with(&x, Ty::Int, |g| g.simple(Ty::Int, d));
                    format!("(List.map (\\{x} -> {body}) {})", self.simple(Ty::IntList, d))
                }
            },
            Ty::MaybeStr if leaf => "Nothing".to_owned(),
            Ty::MaybeStr => format!("(Just {})", self.simple(Ty::Str, d)),
            Ty::R => {
                let own: Vec<String> =
                    self.vars.iter().filter(|(_, t)| *t == Ty::R).map(|(n, _)| n.clone()).collect();
                if !own.is_empty() && self.rng.below(2) == 0 {
                    let r = own[self.rng.below(own.len())].clone();
                    format!("{{ {r} | a = {} }}", self.simple(Ty::Int, d))
                } else {
                    let (a, b) = (self.simple(Ty::Int, d), self.simple(Ty::Str, d));
                    format!("{{ a = {a}, b = {b} }}")
                }
            }
            Ty::U if leaf => "C".to_owned(),
            Ty::U => match self.rng.below(2) {
                0 => format!("(A {})", self.simple(Ty::Int, d)),
                _ => format!("(B {})", self.simple(Ty::Str, d)),
            },
        }
    }

    /// The planted error at a node of `ty`: an operand no context can type (`None` where `ty`
    /// has no such form, and the plant moves to a later node).
    fn wrong(&mut self, ty: Ty, depth: usize) -> Option<String> {
        let d = depth + 1;
        Some(match ty {
            Ty::Int => format!("({} + \"x\")", self.simple(Ty::Int, d)),
            Ty::Str => format!("({} ++ 1)", self.simple(Ty::Str, d)),
            Ty::Bool => format!("({} && 1)", self.simple(Ty::Bool, d)),
            Ty::IntList => format!("({} ++ \"x\")", self.simple(Ty::IntList, d)),
            Ty::U => "(A \"x\")".to_owned(),
            Ty::MaybeStr | Ty::R => return None,
        })
    }
}
