//! Normalized types: the one printer, parser and comparator for Gate B.
//!
//! Both sides of a parity comparison (types decoded from the oracle's `.elmi`, and types
//! inferred by nuni) are brought into one canonical form, then compared structurally. The
//! grammar is the architecture plan's (Data formats, "Normalized type"):
//!
//! ```text
//! T      ::= F ("->" T)?
//! F      ::= Con A+ | A
//! A      ::= Con | Var | "()" | "(" T "," T ("," T)? ")" | "{" (Var "|")? Fields? "}" | "(" T ")"
//! Fields ::= Name ":" T ("," Name ":" T)*
//! Con    ::= Pkg ":" ModName "." Upper        (* one token, e.g. elm/core:Basics.Int *)
//! Var    ::= ("number"|"comparable"|"appendable"|"compappend"|"t") Digit+
//! ```
//!
//! Normalization:
//! - aliases are expanded before a type reaches this module (the decoders do it);
//! - variables are renumbered from 0 in left-to-right preorder of first occurrence, one
//!   counter for all classes, keeping each variable's class;
//! - record fields are sorted by name.
//!
//! A variable's class comes from its *name prefix*, exactly as in Elm 0.19.1
//! (`compiler/src/Data/Name.hs:164-174`): names starting with `number`, `comparable`,
//! `appendable` or `compappend` have that class. [`class_of_name`] is that rule, and every
//! producer of [`RawType`]s must use it.
//!
//! Whitespace between tokens is insignificant: [`parse`] accepts any spacing, so hand-written
//! conformance headers need not match the printer byte for byte.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

/// The constrained type-variable classes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// `number`: `Int` or `Float`.
    Number,
    /// `comparable`: numbers, `Char`, `String`, and lists and tuples of comparables.
    Comparable,
    /// `appendable`: `String` and lists.
    Appendable,
    /// `compappend`: both comparable and appendable.
    CompAppend,
}

impl Class {
    fn prefix(self) -> &'static str {
        match self {
            Class::Number => "number",
            Class::Comparable => "comparable",
            Class::Appendable => "appendable",
            Class::CompAppend => "compappend",
        }
    }
}

/// Elm's class-by-prefix rule (`Data/Name.hs:164-174`).
pub fn class_of_name(name: &str) -> Option<Class> {
    [Class::Number, Class::Comparable, Class::Appendable, Class::CompAppend]
        .into_iter()
        .find(|c| name.starts_with(c.prefix()))
}

/// A type with arbitrary variable names, as produced by a decoder or by nuni, before
/// normalization. Constructor names are already canonical (`pkg:Mod.Name`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RawType {
    /// A type variable with its source name.
    Var(String),
    /// A type constructor applied to arguments.
    Con(String, Vec<RawType>),
    /// A function type.
    Fn(Box<RawType>, Box<RawType>),
    /// The unit type `()`.
    Unit,
    /// A 2- or 3-tuple.
    Tuple(Vec<RawType>),
    /// A record, possibly extensible (`{ r | … }`).
    Record(Option<String>, Vec<(String, RawType)>),
}

/// A normalized type variable: its class and its number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NVar {
    /// The class, if constrained.
    pub class: Option<Class>,
    /// The number, assigned in first-occurrence order.
    pub n: u32,
}

/// A normalized type. Two types are equal exactly when their normalized forms are.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NType {
    /// A type variable.
    Var(NVar),
    /// A type constructor applied to arguments.
    Con(String, Vec<NType>),
    /// A function type.
    Fn(Box<NType>, Box<NType>),
    /// The unit type.
    Unit,
    /// A 2- or 3-tuple.
    Tuple(Vec<NType>),
    /// A record with fields sorted by name.
    Record(Option<NVar>, Vec<(String, NType)>),
}

/// Normalizes a raw type: renumbers variables and sorts record fields.
pub fn normalize(t: &RawType) -> NType {
    let mut names: HashMap<String, NVar> = HashMap::new();
    normalize_in(t, &mut names)
}

fn normalize_in(t: &RawType, names: &mut HashMap<String, NVar>) -> NType {
    let var = |name: &str, names: &mut HashMap<String, NVar>| -> NVar {
        let next = names.len() as u32;
        *names.entry(name.to_owned()).or_insert(NVar { class: class_of_name(name), n: next })
    };
    match t {
        RawType::Var(v) => NType::Var(var(v, names)),
        RawType::Con(c, args) => {
            NType::Con(c.clone(), args.iter().map(|a| normalize_in(a, names)).collect())
        }
        RawType::Fn(a, b) => {
            let a = normalize_in(a, names);
            NType::Fn(Box::new(a), Box::new(normalize_in(b, names)))
        }
        RawType::Unit => NType::Unit,
        RawType::Tuple(ts) => NType::Tuple(ts.iter().map(|a| normalize_in(a, names)).collect()),
        RawType::Record(ext, fields) => {
            // Preorder: the extension variable first, then the fields. Fields are sorted
            // before numbering so that numbering follows the printed (sorted) order.
            let ext = ext.as_ref().map(|e| var(e, names));
            let mut sorted: Vec<&(String, RawType)> = fields.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            let fields =
                sorted.into_iter().map(|(n, t)| (n.clone(), normalize_in(t, names))).collect();
            NType::Record(ext, fields)
        }
    }
}

impl NType {
    /// Renumbers an already-normalized type, so that any `NType` (parsed by hand, or edited
    /// by a test) is in canonical numbering.
    pub fn renormalize(&self) -> NType {
        normalize(&self.to_raw())
    }

    fn to_raw(&self) -> RawType {
        let var = |v: &NVar| format!("{}{}", v.class.map_or("t", Class::prefix), v.n);
        match self {
            NType::Var(v) => RawType::Var(var(v)),
            NType::Con(c, a) => RawType::Con(c.clone(), a.iter().map(NType::to_raw).collect()),
            NType::Fn(a, b) => RawType::Fn(Box::new(a.to_raw()), Box::new(b.to_raw())),
            NType::Unit => RawType::Unit,
            NType::Tuple(ts) => RawType::Tuple(ts.iter().map(NType::to_raw).collect()),
            NType::Record(e, fs) => RawType::Record(
                e.as_ref().map(var),
                fs.iter().map(|(n, t)| (n.clone(), t.to_raw())).collect(),
            ),
        }
    }
}

impl fmt::Display for NVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.class.map_or("t", Class::prefix), self.n)
    }
}

/// Prints in the canonical form: one space around `->`, `:`, `|` and between applied
/// arguments; a space after each `,`; parentheses exactly around a function on the left of
/// `->` and around applied arguments that are applications or functions.
impl fmt::Display for NType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = String::new();
        print_t(self, &mut s);
        f.write_str(&s)
    }
}

fn print_t(t: &NType, out: &mut String) {
    match t {
        NType::Fn(a, b) => {
            if matches!(**a, NType::Fn(..)) {
                out.push('(');
                print_t(a, out);
                out.push(')');
            } else {
                print_t(a, out);
            }
            out.push_str(" -> ");
            print_t(b, out);
        }
        NType::Con(c, args) if !args.is_empty() => {
            out.push_str(c);
            for a in args {
                out.push(' ');
                let wrap =
                    matches!(a, NType::Fn(..)) || matches!(a, NType::Con(_, xs) if !xs.is_empty());
                if wrap {
                    out.push('(');
                    print_t(a, out);
                    out.push(')');
                } else {
                    print_t(a, out);
                }
            }
        }
        _ => print_atom(t, out),
    }
}

fn print_atom(t: &NType, out: &mut String) {
    match t {
        NType::Var(v) => {
            let _ = write!(out, "{v}");
        }
        NType::Con(c, _) => out.push_str(c),
        NType::Unit => out.push_str("()"),
        NType::Tuple(ts) => {
            out.push('(');
            for (i, t) in ts.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                print_t(t, out);
            }
            out.push(')');
        }
        NType::Record(ext, fields) => {
            out.push('{');
            if let Some(e) = ext {
                let _ = write!(out, " {e} |");
            }
            for (i, (name, t)) in fields.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { " " });
                out.push_str(name);
                out.push_str(" : ");
                print_t(t, out);
            }
            if ext.is_some() || !fields.is_empty() {
                out.push(' ');
            }
            out.push('}');
        }
        NType::Fn(..) => unreachable!("functions are printed by print_t"),
    }
}

/// A parse error with the byte offset where it occurred.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseError {
    /// Byte offset into the input.
    pub at: usize,
    /// What was expected.
    pub what: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "normalized type: expected {} at byte {}", self.what, self.at)
    }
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
    Con(String),
    Lower(String),
}

fn lex(s: &str) -> Result<Vec<(usize, Tok)>, ParseError> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    while i < b.len() {
        let c = b[i];
        let start = i;
        let tok = match c {
            b' ' | b'\t' | b'\n' | b'\r' => {
                i += 1;
                continue;
            }
            b'-' if b.get(i + 1) == Some(&b'>') => {
                i += 2;
                Tok::Arrow
            }
            b'(' => {
                i += 1;
                Tok::LParen
            }
            b')' => {
                i += 1;
                Tok::RParen
            }
            b'{' => {
                i += 1;
                Tok::LBrace
            }
            b'}' => {
                i += 1;
                Tok::RBrace
            }
            b',' => {
                i += 1;
                Tok::Comma
            }
            b'|' => {
                i += 1;
                Tok::Bar
            }
            b':' => {
                i += 1;
                Tok::Colon
            }
            _ if ident(c) => {
                // A constructor is one token `pkg:Mod.Upper`; the package may contain `/`
                // and `-`, and is followed immediately by `:` with no space.
                let mut j = i;
                while j < b.len()
                    && (ident(b[j])
                        || b[j] == b'/'
                        || (b[j] == b'-' && b.get(j + 1) != Some(&b'>')))
                {
                    j += 1;
                }
                let pkg = &b[i..j];
                let is_pkg = pkg.contains(&b'/') || pkg == b"app";
                if is_pkg
                    && j < b.len()
                    && b[j] == b':'
                    && j + 1 < b.len()
                    && b[j + 1].is_ascii_uppercase()
                {
                    let mut k = j + 1;
                    while k < b.len() && (ident(b[k]) || b[k] == b'.') {
                        k += 1;
                    }
                    // `ModName "." Upper`: at least one dot, and an uppercase last segment.
                    let path = &s[j + 1..k];
                    match path.rsplit_once('.') {
                        Some((_, last)) if last.starts_with(|c: char| c.is_ascii_uppercase()) => {}
                        _ => {
                            return Err(ParseError {
                                at: start,
                                what: "a constructor `pkg:Mod.Name`",
                            });
                        }
                    }
                    i = k;
                    Tok::Con(s[start..k].to_owned())
                } else {
                    if b[i..j].contains(&b'/')
                        || b[i..j].contains(&b'-')
                        || !b[i].is_ascii_lowercase()
                    {
                        return Err(ParseError { at: start, what: "a variable or field name" });
                    }
                    i = j;
                    Tok::Lower(s[start..j].to_owned())
                }
            }
            _ => return Err(ParseError { at: i, what: "a type" }),
        };
        out.push((start, tok));
    }
    Ok(out)
}

struct Parser {
    toks: Vec<(usize, Tok)>,
    pos: usize,
    end: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|(_, t)| t)
    }
    fn at(&self) -> usize {
        self.toks.get(self.pos).map_or(self.end, |(o, _)| *o)
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == Some(t) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: &Tok, what: &'static str) -> Result<(), ParseError> {
        if self.eat(t) { Ok(()) } else { Err(ParseError { at: self.at(), what }) }
    }

    fn t(&mut self) -> Result<RawType, ParseError> {
        let f = self.f()?;
        if self.eat(&Tok::Arrow) {
            Ok(RawType::Fn(Box::new(f), Box::new(self.t()?)))
        } else {
            Ok(f)
        }
    }

    fn f(&mut self) -> Result<RawType, ParseError> {
        if let Some(Tok::Con(c)) = self.peek().cloned() {
            self.pos += 1;
            let mut args = Vec::new();
            while self.starts_atom() {
                args.push(self.a()?);
            }
            return Ok(RawType::Con(c, args));
        }
        self.a()
    }

    fn starts_atom(&self) -> bool {
        matches!(self.peek(), Some(Tok::Con(_) | Tok::Lower(_) | Tok::LParen | Tok::LBrace))
    }

    fn var(&mut self) -> Result<String, ParseError> {
        match self.peek().cloned() {
            Some(Tok::Lower(v)) if is_var(&v) => {
                self.pos += 1;
                Ok(v)
            }
            _ => Err(ParseError { at: self.at(), what: "a type variable" }),
        }
    }

    fn a(&mut self) -> Result<RawType, ParseError> {
        match self.peek().cloned() {
            Some(Tok::Con(c)) => {
                self.pos += 1;
                Ok(RawType::Con(c, Vec::new()))
            }
            Some(Tok::Lower(_)) => Ok(RawType::Var(self.var()?)),
            Some(Tok::LParen) => {
                self.pos += 1;
                if self.eat(&Tok::RParen) {
                    return Ok(RawType::Unit);
                }
                let first = self.t()?;
                if self.eat(&Tok::RParen) {
                    return Ok(first);
                }
                let mut items = vec![first];
                while self.eat(&Tok::Comma) {
                    items.push(self.t()?);
                }
                self.expect(&Tok::RParen, "`)`")?;
                if items.len() > 3 {
                    return Err(ParseError { at: self.at(), what: "a tuple of 2 or 3 elements" });
                }
                Ok(RawType::Tuple(items))
            }
            Some(Tok::LBrace) => {
                self.pos += 1;
                let mut ext = None;
                // `{ v | ... }` versus `{ field : ... }`: look past one name.
                if matches!(self.toks.get(self.pos + 1), Some((_, Tok::Bar))) {
                    ext = Some(self.var()?);
                    self.pos += 1;
                }
                let mut fields = Vec::new();
                if !self.eat(&Tok::RBrace) {
                    loop {
                        let name = match self.peek().cloned() {
                            Some(Tok::Lower(n)) => {
                                self.pos += 1;
                                n
                            }
                            _ => return Err(ParseError { at: self.at(), what: "a field name" }),
                        };
                        self.expect(&Tok::Colon, "`:`")?;
                        fields.push((name, self.t()?));
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(&Tok::RBrace, "`}`")?;
                }
                Ok(RawType::Record(ext, fields))
            }
            _ => Err(ParseError { at: self.at(), what: "a type" }),
        }
    }
}

/// Whether `s` matches the `Var` production.
fn is_var(s: &str) -> bool {
    let class = class_of_name(s).map_or("t", Class::prefix);
    s.strip_prefix(class).is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
}

/// Parses a normalized type, with any spacing, and renormalizes it.
pub fn parse(s: &str) -> Result<NType, ParseError> {
    let mut p = Parser { toks: lex(s)?, pos: 0, end: s.len() };
    let t = p.t()?;
    if p.pos != p.toks.len() {
        return Err(ParseError { at: p.at(), what: "end of type" });
    }
    Ok(normalize(&t))
}

/// Whether two normalized-type strings denote the same type.
pub fn same(a: &str, b: &str) -> Result<bool, ParseError> {
    Ok(parse(a)? == parse(b)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INT: &str = "elm/core:Basics.Int";

    fn con(c: &str, args: Vec<RawType>) -> RawType {
        RawType::Con(c.to_owned(), args)
    }
    fn var(v: &str) -> RawType {
        RawType::Var(v.to_owned())
    }
    fn fun(a: RawType, b: RawType) -> RawType {
        RawType::Fn(Box::new(a), Box::new(b))
    }

    #[test]
    fn renumbers_in_first_occurrence_preorder_with_one_counter() {
        // (b -> number) -> b -> comparable
        let t = fun(fun(var("b"), var("number")), fun(var("b"), var("comparable")));
        assert_eq!(normalize(&t).to_string(), "(t0 -> number1) -> t0 -> comparable2");
    }

    #[test]
    fn class_follows_name_prefix() {
        assert_eq!(class_of_name("number"), Some(Class::Number));
        assert_eq!(class_of_name("numberX"), Some(Class::Number));
        assert_eq!(class_of_name("comparable1"), Some(Class::Comparable));
        assert_eq!(class_of_name("compappend"), Some(Class::CompAppend));
        assert_eq!(class_of_name("num"), None);
        assert_eq!(class_of_name("a"), None);
    }

    #[test]
    fn prints_parentheses_exactly_where_needed() {
        let maybe = |t| con("elm/core:Maybe.Maybe", vec![t]);
        let t = fun(
            maybe(maybe(con(INT, vec![]))),
            con("elm/core:List.List", vec![fun(var("a"), var("a"))]),
        );
        assert_eq!(
            normalize(&t).to_string(),
            "elm/core:Maybe.Maybe (elm/core:Maybe.Maybe elm/core:Basics.Int) -> elm/core:List.List (t0 -> t0)"
        );
    }

    #[test]
    fn records_sort_fields_and_keep_extension() {
        let t = RawType::Record(
            Some("r".into()),
            vec![("z".into(), var("a")), ("a".into(), con(INT, vec![]))],
        );
        assert_eq!(normalize(&t).to_string(), "{ t0 | a : elm/core:Basics.Int, z : t1 }");
        assert_eq!(normalize(&RawType::Record(None, vec![])).to_string(), "{}");
    }

    #[test]
    fn parse_ignores_whitespace() {
        let canonical = "(t0 -> number1) -> { t2 | x : (t0, ()) }";
        let spaced = "  ( t0->number1 )->{t2|x:(t0,( ))}  ";
        assert_eq!(parse(canonical).unwrap(), parse(spaced).unwrap());
        assert_eq!(parse(spaced).unwrap().to_string(), canonical);
        // Packages with uppercase authors, with no space after a field colon.
        let tight = "{x:NoRedInk/elm-json-decode-pipeline:Json.Decode.Pipeline.T}";
        assert_eq!(
            parse(tight).unwrap().to_string(),
            "{ x : NoRedInk/elm-json-decode-pipeline:Json.Decode.Pipeline.T }"
        );
    }

    #[test]
    fn parse_rejects_malformed() {
        for bad in [
            "",
            "->",
            "Int",
            "t",
            "x0",
            "(t0, t1, t2, t3)",
            "{ x }",
            "t0 t1",
            "elm/core:Basics.Int -> ",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }

    // ---- generated round-trip and mutation-inequality tests ----

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    const CONS: &[&str] = &[
        "elm/core:Basics.Int",
        "elm/core:Maybe.Maybe",
        "app:Main.Tree",
        "elm/json:Json.Decode.Decoder",
    ];
    const VARS: &[&str] = &["a", "b", "number", "comparable", "appendable1", "compappend"];
    const FIELDS: &[&str] = &["x", "y", "name", "age"];

    fn gen_type(r: &mut Rng, depth: u32) -> RawType {
        let leaf = depth == 0 || r.below(3) == 0;
        if leaf {
            return match r.below(3) {
                0 => var(VARS[r.below(VARS.len() as u64) as usize]),
                1 => RawType::Unit,
                _ => con(CONS[r.below(CONS.len() as u64) as usize], vec![]),
            };
        }
        match r.below(4) {
            0 => fun(gen_type(r, depth - 1), gen_type(r, depth - 1)),
            1 => {
                let n = r.below(3);
                con(
                    CONS[r.below(CONS.len() as u64) as usize],
                    (0..n).map(|_| gen_type(r, depth - 1)).collect(),
                )
            }
            2 => RawType::Tuple((0..2 + r.below(2)).map(|_| gen_type(r, depth - 1)).collect()),
            _ => {
                let mut names: Vec<&str> = FIELDS.to_vec();
                let n = 1 + r.below(3) as usize;
                let fields = (0..n)
                    .map(|_| {
                        let k = r.below(names.len() as u64) as usize;
                        (names.remove(k).to_owned(), gen_type(r, depth - 1))
                    })
                    .collect();
                let ext = (r.below(2) == 0).then(|| VARS[r.below(2) as usize].to_owned());
                RawType::Record(ext, fields)
            }
        }
    }

    #[test]
    fn print_then_parse_is_identity_on_10000_types() {
        let mut r = Rng(42);
        for _ in 0..10_000 {
            let t = normalize(&gen_type(&mut r, 4));
            let printed = t.to_string();
            assert_eq!(
                parse(&printed).unwrap_or_else(|e| panic!("{printed}: {e}")),
                t,
                "{printed}"
            );
        }
    }

    /// Every way to change `t` at one point: changed constructor, changed class, a variable
    /// occurrence split off, two variable occurrences swapped, changed arity, a field renamed
    /// or removed. Some are alpha-equivalent to `t` (renaming a variable that occurs once);
    /// [`alpha_equivalent`] tells which.
    fn mutants(t: &NType) -> Vec<NType> {
        let mut out = Vec::new();
        mutate(t, &mut |m| out.push(m), &|x| x.clone());
        // Swap two occurrences holding different variables.
        let vs = vars(t);
        for i in 0..vs.len() {
            for j in i + 1..vs.len() {
                if vs[i] != vs[j] {
                    let mut swapped = vs.clone();
                    swapped.swap(i, j);
                    out.push(with_vars(t, &mut swapped.into_iter()));
                }
            }
        }
        out
    }

    /// Variable occurrences in preorder (a record's extension before its fields).
    fn vars(t: &NType) -> Vec<NVar> {
        fn go(t: &NType, out: &mut Vec<NVar>) {
            match t {
                NType::Var(v) => out.push(*v),
                NType::Con(_, a) | NType::Tuple(a) => a.iter().for_each(|x| go(x, out)),
                NType::Fn(a, b) => {
                    go(a, out);
                    go(b, out);
                }
                NType::Unit => {}
                NType::Record(e, fs) => {
                    out.extend(e.iter().copied());
                    fs.iter().for_each(|(_, x)| go(x, out));
                }
            }
        }
        let mut out = Vec::new();
        go(t, &mut out);
        out
    }

    /// `t` with its variable occurrences replaced, in preorder, by `vs`.
    fn with_vars(t: &NType, vs: &mut impl Iterator<Item = NVar>) -> NType {
        match t {
            NType::Var(_) => NType::Var(vs.next().expect("enough variables")),
            NType::Con(c, a) => NType::Con(c.clone(), a.iter().map(|x| with_vars(x, vs)).collect()),
            NType::Tuple(a) => NType::Tuple(a.iter().map(|x| with_vars(x, vs)).collect()),
            NType::Fn(a, b) => {
                let a = with_vars(a, vs);
                NType::Fn(Box::new(a), Box::new(with_vars(b, vs)))
            }
            NType::Unit => NType::Unit,
            NType::Record(e, fs) => {
                let e = e.map(|_| vs.next().expect("enough variables"));
                NType::Record(e, fs.iter().map(|(n, x)| (n.clone(), with_vars(x, vs))).collect())
            }
        }
    }

    /// Alpha-equivalence decided without `normalize`: the same skeleton once variables are
    /// erased, and a class-preserving bijection between the two variable sequences. Records
    /// compare with fields in their stored order, so both sides must be sorted (normalized
    /// types and their mutants always are, except the field-rename mutant, which changes a
    /// name and therefore the skeleton).
    fn alpha_equivalent(a: &NType, b: &NType) -> bool {
        let erase = |t: &NType| with_vars(t, &mut std::iter::repeat(NVar { class: None, n: 0 }));
        let mut fields_sorted = true;
        fn sorted(t: &NType, ok: &mut bool) {
            match t {
                NType::Con(_, a) | NType::Tuple(a) => a.iter().for_each(|x| sorted(x, ok)),
                NType::Fn(x, y) => {
                    sorted(x, ok);
                    sorted(y, ok);
                }
                NType::Record(_, fs) => {
                    *ok &= fs.windows(2).all(|w| w[0].0 < w[1].0);
                    fs.iter().for_each(|(_, x)| sorted(x, ok));
                }
                NType::Var(_) | NType::Unit => {}
            }
        }
        sorted(a, &mut fields_sorted);
        sorted(b, &mut fields_sorted);
        if !fields_sorted || erase(a) != erase(b) {
            return false;
        }
        let (va, vb) = (vars(a), vars(b));
        let mut ab = HashMap::new();
        let mut ba = HashMap::new();
        va.iter().zip(&vb).all(|(x, y)| {
            x.class == y.class
                && *ab.entry(*x).or_insert(*y) == *y
                && *ba.entry(*y).or_insert(*x) == *x
        })
    }

    fn mutate(t: &NType, emit: &mut dyn FnMut(NType), rebuild: &dyn Fn(NType) -> NType) {
        match t {
            NType::Var(v) => {
                // Change the class, to every other class (or none).
                let classes = [
                    None,
                    Some(Class::Number),
                    Some(Class::Comparable),
                    Some(Class::Appendable),
                    Some(Class::CompAppend),
                ];
                for class in classes.into_iter().filter(|c| *c != v.class) {
                    emit(rebuild(NType::Var(NVar { class, n: v.n })));
                }
                // Split this occurrence off into a fresh variable.
                emit(rebuild(NType::Var(NVar { class: v.class, n: v.n + 1000 })));
            }
            NType::Con(c, args) => {
                emit(rebuild(NType::Con(format!("{c}X"), args.clone())));
                let mut more = args.clone();
                more.push(NType::Unit);
                emit(rebuild(NType::Con(c.clone(), more)));
                if !args.is_empty() {
                    emit(rebuild(NType::Con(c.clone(), args[..args.len() - 1].to_vec())));
                }
                for (i, a) in args.iter().enumerate() {
                    let (c, args) = (c.clone(), args.clone());
                    mutate(a, emit, &move |m| {
                        let mut args = args.clone();
                        args[i] = m;
                        rebuild(NType::Con(c.clone(), args))
                    });
                }
            }
            NType::Fn(a, b) => {
                let (a2, b2) = ((**a).clone(), (**b).clone());
                mutate(a, emit, &|m| rebuild(NType::Fn(Box::new(m), Box::new(b2.clone()))));
                mutate(b, emit, &|m| rebuild(NType::Fn(Box::new(a2.clone()), Box::new(m))));
            }
            NType::Unit => emit(rebuild(NType::Tuple(vec![NType::Unit, NType::Unit]))),
            NType::Tuple(ts) => {
                for (i, x) in ts.iter().enumerate() {
                    let ts = ts.clone();
                    mutate(x, emit, &move |m| {
                        let mut ts = ts.clone();
                        ts[i] = m;
                        rebuild(NType::Tuple(ts))
                    });
                }
            }
            NType::Record(ext, fields) => {
                for i in 0..fields.len() {
                    let mut renamed = fields.clone();
                    renamed[i].0.push('q');
                    emit(rebuild(NType::Record(*ext, renamed)));
                    let mut removed = fields.clone();
                    removed.remove(i);
                    emit(rebuild(NType::Record(*ext, removed)));
                }
                for (i, (_, x)) in fields.iter().enumerate() {
                    let fields = fields.clone();
                    let ext = *ext;
                    mutate(x, emit, &move |m| {
                        let mut fs = fields.clone();
                        fs[i].1 = m;
                        rebuild(NType::Record(ext, fs))
                    });
                }
            }
        }
    }

    /// Builds an `NType` straight from a generated `RawType`, without `normalize`: each
    /// generator variable name gets a fixed number and class, and record fields are sorted.
    /// The oracle below must not depend on the code under test.
    fn direct(t: &RawType) -> NType {
        let var = |v: &str| {
            let n = VARS.iter().position(|x| *x == v).expect("generator variable") as u32;
            let class = [
                None,
                None,
                Some(Class::Number),
                Some(Class::Comparable),
                Some(Class::Appendable),
                Some(Class::CompAppend),
            ][n as usize];
            NVar { class, n }
        };
        match t {
            RawType::Var(v) => NType::Var(var(v)),
            RawType::Con(c, a) => NType::Con(c.clone(), a.iter().map(direct).collect()),
            RawType::Fn(a, b) => NType::Fn(Box::new(direct(a)), Box::new(direct(b))),
            RawType::Unit => NType::Unit,
            RawType::Tuple(a) => NType::Tuple(a.iter().map(direct).collect()),
            RawType::Record(e, fs) => {
                let mut fs: Vec<(String, NType)> =
                    fs.iter().map(|(n, x)| (n.clone(), direct(x))).collect();
                fs.sort_by(|a, b| a.0.cmp(&b.0));
                NType::Record(e.as_deref().map(var), fs)
            }
        }
    }

    #[test]
    fn comparator_respects_variable_sharing_and_classes() {
        let cases = [
            ("t0 -> t0", "t0 -> t1", false),
            ("t0 -> t1 -> t0", "t0 -> t1 -> t1", false),
            ("t5 -> t3", "t0 -> t1", true),
            ("t7 -> t7", "t0 -> t0", true),
            ("number0", "t0", false),
            ("comparable3 -> comparable3", "comparable0 -> comparable0", true),
            ("comparable0 -> appendable1", "comparable0 -> comparable1", false),
        ];
        for (a, b, expect) in cases {
            assert_eq!(same(a, b).unwrap(), expect, "{a} vs {b}");
        }
    }

    #[test]
    fn comparator_equality_is_exactly_alpha_equivalence() {
        let mut r = Rng(7);
        let (mut unequal, mut swaps) = (0, 0);
        for _ in 0..2_000 {
            let t = direct(&gen_type(&mut r, 3));
            let s = t.to_string();
            let n_vars = vars(&t).len();
            for m in mutants(&t) {
                let ms = m.renormalize().to_string();
                let expect_same = alpha_equivalent(&t, &m);
                assert_eq!(same(&s, &ms).unwrap(), expect_same, "{s}  vs mutant  {ms}");
                if !expect_same {
                    unequal += 1;
                    if vars(&m).len() == n_vars
                        && with_vars(&m, &mut std::iter::repeat(NVar { class: None, n: 0 }))
                            == with_vars(&t, &mut std::iter::repeat(NVar { class: None, n: 0 }))
                    {
                        swaps += 1;
                    }
                }
            }
        }
        assert!(unequal > 10_000, "too few unequal mutants: {unequal}");
        assert!(swaps > 1_000, "too few variable-only mutants: {swaps}");
    }

    #[test]
    fn swapping_variables_is_detected() {
        let t = parse("t0 -> t1 -> t0").unwrap();
        let swapped = parse("t1 -> t0 -> t0").unwrap();
        assert_ne!(t, swapped);
        assert!(
            !alpha_equivalent(&t, &with_vars(&t, &mut vars(&swapped).into_iter())) || t == swapped
        );
        assert!(alpha_equivalent(&parse("t0 -> t1").unwrap(), &parse("t1 -> t0").unwrap()));
    }
}
