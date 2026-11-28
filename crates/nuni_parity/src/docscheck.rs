//! Checks a decoded package interface against the package's own `docs.json`.
//!
//! `docs.json` is written by the official compiler from the same interfaces, and every Elm
//! package in `~/.elm` ships one, so it is an oracle for the `.elmi`/`artifacts.dat` decoder
//! that is independent of nuni. It lists, per exposed module: values and binops with their
//! types (aliases as written), unions with their parameters and cases (`cases: []` when the
//! union is exposed without constructors), and aliases with their parameters and body.
//!
//! The projection compared (milestone 1 plan, Invariants & verification):
//! - values and binops: the alias-preserving normalized type; binops also associativity and
//!   precedence;
//! - an `Open` union: parameter count and every constructor's argument types;
//! - a `Closed` union: name and parameter count, with no cases;
//! - aliases: parameter count and body;
//! - `Private` unions and aliases: absent from `docs.json`.
//!
//! Type strings in `docs.json` are Elm type syntax with module-qualified constructors
//! (`Basics.Float`, `List.List a`). [`parse_elm_type`] reads them; a module name is mapped to
//! its package by the caller.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::elmbin::{self, AliasVis, Aliases, Assoc, DependencyInterface, UnionVis};
use nuni_suite::normtype::{NType, RawType, normalize};

/// One module of `docs.json`.
#[derive(Deserialize, Debug)]
pub struct DocsModule {
    /// The module name.
    pub name: String,
    /// Exposed unions.
    pub unions: Vec<DocsUnion>,
    /// Exposed aliases.
    pub aliases: Vec<DocsAlias>,
    /// Exposed values.
    pub values: Vec<DocsValue>,
    /// Exposed operators.
    pub binops: Vec<DocsBinop>,
}

/// A union in `docs.json`.
#[derive(Deserialize, Debug)]
pub struct DocsUnion {
    /// Its name.
    pub name: String,
    /// Its parameters.
    pub args: Vec<String>,
    /// `(constructor, argument types)`; empty for a closed union.
    pub cases: Vec<(String, Vec<String>)>,
}

/// An alias in `docs.json`.
#[derive(Deserialize, Debug)]
pub struct DocsAlias {
    /// Its name.
    pub name: String,
    /// Its parameters.
    pub args: Vec<String>,
    /// Its body.
    #[serde(rename = "type")]
    pub tipe: String,
}

/// A value in `docs.json`.
#[derive(Deserialize, Debug)]
pub struct DocsValue {
    /// Its name.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub tipe: String,
}

/// An operator in `docs.json`.
#[derive(Deserialize, Debug)]
pub struct DocsBinop {
    /// The operator.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub tipe: String,
    /// `left`, `non` or `right`.
    pub associativity: String,
    /// 0 to 9.
    pub precedence: i64,
}

/// Parses an Elm type as written in `docs.json`. `package_of` maps a module name to the
/// package that defines it.
pub fn parse_elm_type(s: &str, package_of: &dyn Fn(&str) -> String) -> Result<RawType, String> {
    let toks = lex(s)?;
    let mut p = P { toks, pos: 0, package_of };
    let t = p.t()?;
    if p.pos != p.toks.len() {
        return Err(format!("trailing input in type {s:?}"));
    }
    Ok(t)
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Tok {
    Arrow,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Bar,
    Upper(String),
    Lower(String),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        let single = match c {
            b' ' | b'\n' | b'\t' | b'\r' => {
                i += 1;
                continue;
            }
            b'(' => Some(Tok::LParen),
            b')' => Some(Tok::RParen),
            b'{' => Some(Tok::LBrace),
            b'}' => Some(Tok::RBrace),
            b',' => Some(Tok::Comma),
            b':' => Some(Tok::Colon),
            b'|' => Some(Tok::Bar),
            _ => None,
        };
        if let Some(t) = single {
            out.push(t);
            i += 1;
            continue;
        }
        if c == b'-' && b.get(i + 1) == Some(&b'>') {
            out.push(Tok::Arrow);
            i += 2;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            // A dotted path: `List.List`, or a lowercase name.
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            let word = s[start..i].to_owned();
            out.push(if c.is_ascii_uppercase() { Tok::Upper(word) } else { Tok::Lower(word) });
            continue;
        }
        return Err(format!("unexpected {:?} in type {s:?}", c as char));
    }
    Ok(out)
}

struct P<'a> {
    toks: Vec<Tok>,
    pos: usize,
    package_of: &'a dyn Fn(&str) -> String,
}

impl P<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn eat(&mut self, t: &Tok) -> bool {
        let hit = self.peek() == Some(t);
        if hit {
            self.pos += 1;
        }
        hit
    }
    fn t(&mut self) -> Result<RawType, String> {
        let f = self.f()?;
        if self.eat(&Tok::Arrow) {
            Ok(RawType::Fn(Box::new(f), Box::new(self.t()?)))
        } else {
            Ok(f)
        }
    }
    fn con(&self, path: &str) -> Result<String, String> {
        let (module, name) =
            path.rsplit_once('.').ok_or_else(|| format!("unqualified constructor {path:?}"))?;
        Ok(format!("{}:{module}.{name}", (self.package_of)(module)))
    }
    fn f(&mut self) -> Result<RawType, String> {
        if let Some(Tok::Upper(c)) = self.peek().cloned() {
            self.pos += 1;
            let mut args = Vec::new();
            while matches!(
                self.peek(),
                Some(Tok::Upper(_) | Tok::Lower(_) | Tok::LParen | Tok::LBrace)
            ) {
                args.push(self.a()?);
            }
            return Ok(RawType::Con(self.con(&c)?, args));
        }
        self.a()
    }
    fn a(&mut self) -> Result<RawType, String> {
        match self.peek().cloned() {
            Some(Tok::Upper(c)) => {
                self.pos += 1;
                Ok(RawType::Con(self.con(&c)?, vec![]))
            }
            Some(Tok::Lower(v)) => {
                self.pos += 1;
                Ok(RawType::Var(v))
            }
            Some(Tok::LParen) => {
                self.pos += 1;
                if self.eat(&Tok::RParen) {
                    return Ok(RawType::Unit);
                }
                let first = self.t()?;
                let mut items = vec![first];
                while self.eat(&Tok::Comma) {
                    items.push(self.t()?);
                }
                if !self.eat(&Tok::RParen) {
                    return Err("expected `)`".into());
                }
                Ok(if items.len() == 1 {
                    items.pop().expect("one item")
                } else {
                    RawType::Tuple(items)
                })
            }
            Some(Tok::LBrace) => {
                self.pos += 1;
                let mut ext = None;
                if let (Some(Tok::Lower(v)), Some(Tok::Bar)) =
                    (self.toks.get(self.pos).cloned(), self.toks.get(self.pos + 1))
                {
                    ext = Some(v);
                    self.pos += 2;
                }
                let mut fields = Vec::new();
                if !self.eat(&Tok::RBrace) {
                    loop {
                        let Some(Tok::Lower(n)) = self.peek().cloned() else {
                            return Err("expected a field name".into());
                        };
                        self.pos += 1;
                        if !self.eat(&Tok::Colon) {
                            return Err("expected `:`".into());
                        }
                        fields.push((n, self.t()?));
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    if !self.eat(&Tok::RBrace) {
                        return Err("expected `}`".into());
                    }
                }
                Ok(RawType::Record(ext, fields))
            }
            other => Err(format!("unexpected {other:?}")),
        }
    }
}

/// Wraps a declaration's parameters and parts in one type so that variables are numbered
/// jointly: `params` then `parts`, under a marker constructor.
fn joint(tag: &str, params: &[String], parts: Vec<RawType>) -> NType {
    let mut args: Vec<RawType> = params.iter().map(|p| RawType::Var(p.clone())).collect();
    args.extend(parts);
    normalize(&RawType::Con(format!("${tag}"), args))
}

/// Compares the decoded interfaces of one package with its `docs.json`. Returns every
/// mismatch found, as human-readable lines; empty means they agree.
pub fn compare_package(
    ifaces: &[(String, DependencyInterface)],
    docs: &[DocsModule],
    package_of: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let mut problems = Vec::new();
    let public: BTreeMap<&str, &elmbin::Interface> = ifaces
        .iter()
        .filter_map(|(m, d)| match d {
            DependencyInterface::Public(i) => Some((m.as_str(), i)),
            DependencyInterface::Private(..) => None,
        })
        .collect();
    let doc_names: BTreeSet<&str> = docs.iter().map(|m| m.name.as_str()).collect();
    let iface_names: BTreeSet<&str> = public.keys().copied().collect();
    if doc_names != iface_names {
        problems.push(format!(
            "exposed modules differ: docs {doc_names:?} vs interfaces {iface_names:?}"
        ));
    }
    let parse = |s: &str, what: &str, problems: &mut Vec<String>| -> Option<RawType> {
        parse_elm_type(s, package_of).map_err(|e| problems.push(format!("{what}: {e}"))).ok()
    };
    for m in docs {
        let Some(iface) = public.get(m.name.as_str()) else { continue };
        let at = |item: &str| format!("{}.{item}", m.name);

        // Values.
        let ivals: BTreeMap<&str, &elmbin::Annotation> =
            iface.values.iter().map(|(n, a)| (n.as_str(), a)).collect();
        let dvals: BTreeSet<&str> = m.values.iter().map(|v| v.name.as_str()).collect();
        if dvals != ivals.keys().copied().collect() {
            problems.push(format!("{}: value names differ", m.name));
        }
        for v in &m.values {
            let (Some(a), Some(d)) =
                (ivals.get(v.name.as_str()), parse(&v.tipe, &at(&v.name), &mut problems))
            else {
                continue;
            };
            let ours = normalize(&elmbin::to_raw(&a.tipe, Aliases::Keep));
            if ours != normalize(&d) {
                problems.push(format!("{}: {} vs docs {}", at(&v.name), ours, normalize(&d)));
            }
        }

        // Binops.
        let iops: BTreeMap<&str, &elmbin::Binop> =
            iface.binops.iter().map(|(n, b)| (n.as_str(), b)).collect();
        if m.binops.len() != iops.len() {
            problems.push(format!("{}: binop count differs", m.name));
        }
        for b in &m.binops {
            let Some(op) = iops.get(b.name.as_str()) else {
                problems.push(format!("{}: binop missing", at(&b.name)));
                continue;
            };
            let assoc = match op.assoc {
                Assoc::Left => "left",
                Assoc::Non => "non",
                Assoc::Right => "right",
            };
            if assoc != b.associativity || op.prec != b.precedence {
                problems.push(format!(
                    "{}: {assoc} {} vs docs {} {}",
                    at(&b.name),
                    op.prec,
                    b.associativity,
                    b.precedence
                ));
            }
            if let Some(d) = parse(&b.tipe, &at(&b.name), &mut problems) {
                let ours = normalize(&elmbin::to_raw(&op.annotation.tipe, Aliases::Keep));
                if ours != normalize(&d) {
                    problems.push(format!("{}: {} vs docs {}", at(&b.name), ours, normalize(&d)));
                }
            }
        }

        // Unions.
        let dunions: BTreeMap<&str, &DocsUnion> =
            m.unions.iter().map(|u| (u.name.as_str(), u)).collect();
        for (name, vis, u) in &iface.unions {
            let doc = dunions.get(name.as_str());
            match (vis, doc) {
                (UnionVis::Private, None) => {}
                (UnionVis::Private, Some(_)) => {
                    problems.push(format!("{}: private union in docs", at(name)))
                }
                (_, None) => {
                    problems.push(format!("{}: exposed union missing from docs", at(name)))
                }
                (UnionVis::Closed, Some(d)) => {
                    if !d.cases.is_empty() || d.args.len() != u.vars.len() {
                        problems.push(format!("{}: closed union differs from docs", at(name)));
                    }
                }
                (UnionVis::Open, Some(d)) => {
                    if d.args.len() != u.vars.len() || d.cases.len() != u.ctors.len() {
                        problems.push(format!("{}: open union shape differs from docs", at(name)));
                        continue;
                    }
                    for (c, (dname, dargs)) in u.ctors.iter().zip(&d.cases) {
                        let parsed: Option<Vec<RawType>> =
                            dargs.iter().map(|s| parse(s, &at(dname), &mut problems)).collect();
                        let Some(parsed) = parsed else { continue };
                        let ours = joint(
                            &c.name,
                            &u.vars,
                            c.args.iter().map(|t| elmbin::to_raw(t, Aliases::Keep)).collect(),
                        );
                        let theirs = joint(dname, &d.args, parsed);
                        if ours != theirs {
                            problems
                                .push(format!("{}: constructor {ours} vs docs {theirs}", at(name)));
                        }
                    }
                }
            }
        }
        let exposed_unions =
            iface.unions.iter().filter(|(_, v, _)| *v != UnionVis::Private).count();
        if exposed_unions != m.unions.len() {
            problems.push(format!("{}: exposed union count differs", m.name));
        }

        // Aliases.
        let daliases: BTreeMap<&str, &DocsAlias> =
            m.aliases.iter().map(|a| (a.name.as_str(), a)).collect();
        for (name, vis, a) in &iface.aliases {
            match (vis, daliases.get(name.as_str())) {
                (AliasVis::Private, None) => {}
                (AliasVis::Private, Some(_)) => {
                    problems.push(format!("{}: private alias in docs", at(name)))
                }
                (AliasVis::Public, None) => {
                    problems.push(format!("{}: public alias missing from docs", at(name)))
                }
                (AliasVis::Public, Some(d)) => {
                    let Some(body) = parse(&d.tipe, &at(name), &mut problems) else { continue };
                    let ours = joint(name, &a.vars, vec![elmbin::to_raw(&a.body, Aliases::Keep)]);
                    let theirs = joint(name, &d.args, vec![body]);
                    if ours != theirs {
                        problems.push(format!("{}: alias {ours} vs docs {theirs}", at(name)));
                    }
                }
            }
        }
        let public_aliases =
            iface.aliases.iter().filter(|(_, v, _)| *v == AliasVis::Public).count();
        if public_aliases != m.aliases.len() {
            problems.push(format!("{}: public alias count differs", m.name));
        }
    }
    problems
}

/// Expands aliases in a `docs.json` type using the alias definitions listed in `docs` (an
/// implementation independent of the decoder's, used as its oracle). `package_of` must be
/// the same mapping used to parse the types.
pub fn expand_docs_aliases(
    t: &RawType,
    docs: &[&DocsModule],
    package_of: &dyn Fn(&str) -> String,
) -> Result<RawType, String> {
    let mut table: BTreeMap<String, (Vec<String>, RawType)> = BTreeMap::new();
    for m in docs {
        for a in &m.aliases {
            let body = parse_elm_type(&a.tipe, package_of)?;
            table.insert(
                format!("{}:{}.{}", package_of(&m.name), m.name, a.name),
                (a.args.clone(), body),
            );
        }
    }
    fn subst(t: &RawType, env: &BTreeMap<String, RawType>) -> RawType {
        match t {
            RawType::Var(v) => env.get(v).cloned().unwrap_or_else(|| t.clone()),
            RawType::Con(c, a) => {
                RawType::Con(c.clone(), a.iter().map(|x| subst(x, env)).collect())
            }
            RawType::Fn(a, b) => RawType::Fn(Box::new(subst(a, env)), Box::new(subst(b, env))),
            RawType::Unit => RawType::Unit,
            RawType::Tuple(a) => RawType::Tuple(a.iter().map(|x| subst(x, env)).collect()),
            RawType::Record(e, fs) => {
                let fs: Vec<_> = fs.iter().map(|(n, x)| (n.clone(), subst(x, env))).collect();
                match e.as_ref().and_then(|e| env.get(e)) {
                    Some(RawType::Record(e2, more)) => {
                        let mut all = more.clone();
                        all.extend(fs);
                        RawType::Record(e2.clone(), all)
                    }
                    Some(RawType::Var(v)) => RawType::Record(Some(v.clone()), fs),
                    _ => RawType::Record(e.clone(), fs),
                }
            }
        }
    }
    fn go(
        t: &RawType,
        table: &BTreeMap<String, (Vec<String>, RawType)>,
        depth: u32,
    ) -> Result<RawType, String> {
        if depth > 100 {
            return Err("alias expansion too deep".into());
        }
        Ok(match t {
            RawType::Con(c, args) => {
                let args =
                    args.iter().map(|a| go(a, table, depth + 1)).collect::<Result<Vec<_>, _>>()?;
                match table.get(c) {
                    Some((params, body)) if params.len() == args.len() => {
                        let env = params.iter().cloned().zip(args).collect();
                        go(&subst(body, &env), table, depth + 1)?
                    }
                    _ => RawType::Con(c.clone(), args),
                }
            }
            RawType::Fn(a, b) => {
                RawType::Fn(Box::new(go(a, table, depth + 1)?), Box::new(go(b, table, depth + 1)?))
            }
            RawType::Tuple(a) => {
                RawType::Tuple(a.iter().map(|x| go(x, table, depth + 1)).collect::<Result<_, _>>()?)
            }
            RawType::Record(e, fs) => RawType::Record(
                e.clone(),
                fs.iter()
                    .map(|(n, x)| Ok((n.clone(), go(x, table, depth + 1)?)))
                    .collect::<Result<_, String>>()?,
            ),
            RawType::Var(_) | RawType::Unit => t.clone(),
        })
    }
    go(t, &table, 0)
}

/// Compares every exposed value's alias-*expanded* type (Gate B's form) with the same
/// value's `docs.json` type expanded by [`expand_docs_aliases`]. `alias_docs` must hold
/// every module whose aliases the values may mention, this package's included.
pub fn compare_expanded(
    ifaces: &[(String, DependencyInterface)],
    docs: &[DocsModule],
    alias_docs: &[&DocsModule],
    package_of: &dyn Fn(&str) -> String,
) -> (Vec<String>, usize) {
    let mut problems = Vec::new();
    let mut compared = 0;
    for (module, d) in ifaces {
        let DependencyInterface::Public(iface) = d else { continue };
        let Some(m) = docs.iter().find(|m| &m.name == module) else { continue };
        for v in &m.values {
            let Some((_, ann)) = iface.values.iter().find(|(n, _)| *n == v.name) else { continue };
            let theirs = parse_elm_type(&v.tipe, package_of)
                .and_then(|t| expand_docs_aliases(&t, alias_docs, package_of));
            match theirs {
                Err(e) => problems.push(format!("{module}.{}: {e}", v.name)),
                Ok(theirs) => {
                    let ours = normalize(&elmbin::to_raw(&ann.tipe, Aliases::Expand));
                    if ours != normalize(&theirs) {
                        problems.push(format!(
                            "{module}.{}: {ours} vs docs {}",
                            v.name,
                            normalize(&theirs)
                        ));
                    }
                    compared += 1;
                }
            }
        }
    }
    (problems, compared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docs_type_syntax() {
        let pkg = |_: &str| "elm/core".to_owned();
        let t = parse_elm_type(
            "(a -> Basics.Bool) -> List.List a -> ( List.List a, { b | x : () } )",
            &pkg,
        )
        .unwrap();
        assert_eq!(
            normalize(&t).to_string(),
            "(t0 -> elm/core:Basics.Bool) -> elm/core:List.List t0 -> (elm/core:List.List t0, { t1 | x : () })"
        );
        assert!(parse_elm_type("Int", &pkg).is_err(), "unqualified constructors are rejected");
    }
}
