//! A decoder for the elm 0.19.1 compiler's binary artifacts: `.elmi` interface files and the
//! interface part of a package's `artifacts.dat`.
//!
//! Both are written by Haskell's `Data.Binary` (`builder/src/File.hs:67`, `encodeFile`: no
//! header, no compression). The encoding rules used here, all verified against
//! elm/compiler at tag 0.19.1:
//!
//! - `Int` is an `Int64`, big-endian. `Word16` is big-endian. `()` is zero bytes.
//! - A list is an `Int64` count followed by the elements. `Map` and `Set` are the same, with
//!   entries in ascending key order. A tuple is its fields in order. `Maybe` is a tag byte
//!   (0 `Nothing`, 1 `Just`) and the value.
//! - A `Name` (and `Pkg.Name`'s two halves) is one length byte followed by UTF-8 bytes
//!   (`Data/Utf8.hs:517`, `getUnder256`; `Data/Name.hs:80`; `Elm/Package.hs:275`).
//! - `Version` is three `Word8`s, or a `255` byte followed by three `Word16`s
//!   (`Elm/Version.hs:120-139`).
//! - `Interface` is `home, values, unions, aliases, binops` (`Elm/Interface.hs:200`).
//!   Union visibility tags: 0 Open, 1 Closed, 2 Private. Alias tags: 0 Public, 1 Private.
//!   `DependencyInterface`: 0 `Public iface`, 1 `Private pkg unions aliases`.
//! - `Can.Type` tags (`AST/Canonical.hs:353-382`): 0 `TLambda`, 1 `TVar`, 2 `TRecord`,
//!   3 `TUnit`, 4 `TTuple`, 5 `TAlias`, 6 `TType` with a list argument, and `n ≥ 7` a `TType`
//!   with `n - 7` inline arguments. `AliasType` is 0 `Holey`, 1 `Filled`.
//! - `.elmi` is a bare `Interface` (`Build.hs:730`). `artifacts.dat` is
//!   `ArtifactCache { Set Fingerprint, Artifacts { Map Raw DependencyInterface, GlobalGraph } }`
//!   (`Elm/Details.hs:414,826-833`), with `Fingerprint = Map Pkg.Name Version`. The
//!   interfaces come before the object graph, so [`read_artifacts_ifaces`] stops after them
//!   and reports where they end.
//!
//! Every read is bounds-checked, and no preallocation exceeds the bytes that remain. Type
//! terms deeper than [`MAX_TYPE_DEPTH`] are an error. Decoding recurses, so callers run it on
//! a 64 MiB-stack thread ([`nuni_base::on_big_stack`]); there, malformed input gives a
//! [`DecodeError`] and nothing panics or overflows.

use std::collections::HashMap;
use std::fmt;

use nuni_suite::normtype::RawType;

/// The deepest type term the decoder accepts (architecture I5: type-term depth).
pub const MAX_TYPE_DEPTH: u32 = 10_000;

/// Why decoding failed, and where.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DecodeError {
    /// Byte offset of the failing read.
    pub offset: usize,
    /// What was being read.
    pub what: String,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "malformed Elm binary at byte {}: {}", self.offset, self.what)
    }
}

impl std::error::Error for DecodeError {}

type Result<T> = std::result::Result<T, DecodeError>;

/// A package name `author/project`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PkgName {
    /// The author.
    pub author: String,
    /// The project.
    pub project: String,
}

impl PkgName {
    /// The name in parity form: `author/project`, except that Elm's dummy application
    /// package `author/project` (`Elm/Package.hs:117`) prints as `app`.
    pub fn parity_name(&self) -> String {
        if self.author == "author" && self.project == "project" {
            "app".to_owned()
        } else {
            format!("{}/{}", self.author, self.project)
        }
    }
}

/// `ModuleName.Canonical`: a package and a module name.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Canonical {
    /// The package that defines the module.
    pub pkg: PkgName,
    /// The dotted module name.
    pub module: String,
}

/// `Can.Type`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Type {
    /// `a -> b`.
    Lambda(Box<Type>, Box<Type>),
    /// A type variable.
    Var(String),
    /// A union type applied to arguments.
    Type(Canonical, String, Vec<Type>),
    /// A record: fields `(name, source-order index, type)` and an optional extension.
    Record(Vec<(String, u16, Type)>, Option<String>),
    /// `()`.
    Unit,
    /// A 2- or 3-tuple.
    Tuple(Box<Type>, Box<Type>, Option<Box<Type>>),
    /// An alias application with its arguments and its expansion.
    Alias(Canonical, String, Vec<(String, Type)>, AliasType),
}

/// How an alias's expansion is stored.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AliasType {
    /// The body still mentions the alias's parameters; substitute the arguments.
    Holey(Box<Type>),
    /// The body is already instantiated.
    Filled(Box<Type>),
}

/// `Can.Annotation`: free variables and a type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Annotation {
    /// The quantified variables.
    pub free: Vec<String>,
    /// The type.
    pub tipe: Type,
}

/// `Can.Ctor`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ctor {
    /// The constructor name.
    pub name: String,
    /// Its zero-based index in the union.
    pub index: i64,
    /// The cached argument count.
    pub arity: i64,
    /// The argument types.
    pub args: Vec<Type>,
}

/// `Can.Union`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Union {
    /// Type parameters.
    pub vars: Vec<String>,
    /// Constructors.
    pub ctors: Vec<Ctor>,
    /// The cached constructor count.
    pub num_alts: i64,
    /// `CtorOpts`: 0 Normal, 1 Enum, 2 Unbox.
    pub opts: u8,
}

impl Union {
    /// The type of constructor `ctor` of this union, named `name` and defined in `home`:
    /// its arguments, then the union applied to its parameters (`Just : a -> Maybe a`).
    pub fn ctor_type(&self, home: Canonical, name: &str, ctor: &Ctor) -> Type {
        let result =
            Type::Type(home, name.to_owned(), self.vars.iter().cloned().map(Type::Var).collect());
        ctor.args
            .iter()
            .rev()
            .fold(result, |acc, arg| Type::Lambda(Box::new(arg.clone()), Box::new(acc)))
    }
}

/// `Can.Alias`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Alias {
    /// Type parameters.
    pub vars: Vec<String>,
    /// The aliased type.
    pub body: Type,
}

/// A union's visibility in an interface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnionVis {
    /// Exposed with its constructors.
    Open,
    /// Exposed without constructors.
    Closed,
    /// Not exposed.
    Private,
}

/// An alias's visibility in an interface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AliasVis {
    /// Exposed.
    Public,
    /// Not exposed.
    Private,
}

/// Operator associativity.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Assoc {
    /// Left-associative.
    Left,
    /// Non-associative.
    Non,
    /// Right-associative.
    Right,
}

/// `Interface.Binop`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Binop {
    /// The function the operator stands for.
    pub func: String,
    /// The operator's type.
    pub annotation: Annotation,
    /// Associativity.
    pub assoc: Assoc,
    /// Precedence, 0 to 9.
    pub prec: i64,
}

/// `Elm.Interface`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Interface {
    /// The package the module belongs to.
    pub home: PkgName,
    /// Exposed values (every top-level value when the module exposes `(..)`).
    pub values: Vec<(String, Annotation)>,
    /// Unions with their visibility.
    pub unions: Vec<(String, UnionVis, Union)>,
    /// Aliases with their visibility.
    pub aliases: Vec<(String, AliasVis, Alias)>,
    /// Operators.
    pub binops: Vec<(String, Binop)>,
}

/// `Interface.DependencyInterface`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DependencyInterface {
    /// An exposed module's full interface.
    Public(Interface),
    /// A hidden module: only what exposed modules need of it.
    Private(PkgName, Vec<(String, Union)>, Vec<(String, Alias)>),
}

/// A bounds-checked cursor over `Data.Binary` bytes (also used by [`crate::elmo`]).
pub(crate) struct Reader<'a> {
    pub(crate) buf: &'a [u8],
    pub(crate) pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn err<T>(&self, what: impl Into<String>) -> Result<T> {
        Err(DecodeError { offset: self.pos, what: what.into() })
    }

    pub(crate) fn take(&mut self, n: usize, what: &str) -> Result<&'a [u8]> {
        match self.buf.get(self.pos..self.pos.saturating_add(n)) {
            Some(s) if self.pos.checked_add(n).is_some() => {
                self.pos += n;
                Ok(s)
            }
            _ => self.err(format!("{what}: needed {n} bytes")),
        }
    }

    pub(crate) fn u8(&mut self, what: &str) -> Result<u8> {
        Ok(self.take(1, what)?[0])
    }

    pub(crate) fn u16(&mut self, what: &str) -> Result<u16> {
        let b = self.take(2, what)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub(crate) fn int(&mut self, what: &str) -> Result<i64> {
        let b = self.take(8, what)?;
        Ok(i64::from_be_bytes(b.try_into().expect("8 bytes")))
    }

    pub(crate) fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// An element count, rejected when negative or when even one byte per element cannot
    /// fit in the rest of the input (every encoded element here takes at least one byte,
    /// except `()`, which is only used as a map value next to a non-empty key).
    pub(crate) fn count(&mut self, what: &str) -> Result<usize> {
        let at = self.pos;
        let n = self.int(what)?;
        if n < 0 || n as u64 > self.remaining() as u64 {
            return Err(DecodeError { offset: at, what: format!("{what}: bad count {n}") });
        }
        Ok(n as usize)
    }

    pub(crate) fn name(&mut self, what: &str) -> Result<String> {
        let at = self.pos;
        let len = self.u8(what)? as usize;
        let bytes = self.take(len, what)?;
        String::from_utf8(bytes.to_vec())
            .map_err(|_| DecodeError { offset: at, what: format!("{what}: invalid UTF-8") })
    }

    pub(crate) fn list<T>(
        &mut self,
        what: &str,
        mut f: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let n = self.count(what)?;
        // Never reserve more memory than the input could describe.
        let mut out = Vec::with_capacity(n.min(self.remaining() / size_of::<T>().max(1)));
        for _ in 0..n {
            out.push(f(self)?);
        }
        Ok(out)
    }

    pub(crate) fn maybe<T>(
        &mut self,
        what: &str,
        f: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<Option<T>> {
        match self.u8(what)? {
            0 => Ok(None),
            1 => Ok(Some(f(self)?)),
            t => self.err(format!("{what}: Maybe tag {t}")),
        }
    }

    pub(crate) fn pkg(&mut self) -> Result<PkgName> {
        Ok(PkgName { author: self.name("package author")?, project: self.name("package project")? })
    }

    pub(crate) fn canonical(&mut self) -> Result<Canonical> {
        Ok(Canonical { pkg: self.pkg()?, module: self.name("module name")? })
    }

    fn version(&mut self) -> Result<[u16; 3]> {
        let major = self.u8("version")?;
        if major == 255 {
            Ok([self.u16("version")?, self.u16("version")?, self.u16("version")?])
        } else {
            Ok([u16::from(major), u16::from(self.u8("version")?), u16::from(self.u8("version")?)])
        }
    }

    /// Decodes a `Can.Type`. The recursion passes through this function at every level, so
    /// its frame is kept small: each constructor is decoded by a separate non-inlined helper,
    /// and the depth limit (I5: type-term depth at most [`MAX_TYPE_DEPTH`]) fits in the
    /// 64 MiB stack every decoding thread runs on (see [`nuni_base::on_big_stack`]).
    pub(crate) fn tipe(&mut self, depth: u32) -> Result<Type> {
        if depth >= MAX_TYPE_DEPTH {
            return self.too_deep();
        }
        let d = depth + 1;
        match self.u8("type tag")? {
            0 => self.t_lambda(d),
            1 => Ok(Type::Var(self.name("type variable")?)),
            2 => self.t_record(d),
            3 => Ok(Type::Unit),
            4 => self.t_tuple(d),
            5 => self.t_alias(d),
            6 => self.t_type_list(d),
            n => self.t_type_inline(d, n - 7),
        }
    }

    #[inline(never)]
    #[cold]
    fn too_deep(&self) -> Result<Type> {
        self.err(format!("type nested deeper than {MAX_TYPE_DEPTH}"))
    }

    #[inline(never)]
    fn t_lambda(&mut self, d: u32) -> Result<Type> {
        let a = self.tipe(d)?;
        let b = self.tipe(d)?;
        Ok(Type::Lambda(Box::new(a), Box::new(b)))
    }

    #[inline(never)]
    fn t_record(&mut self, d: u32) -> Result<Type> {
        let fields = self.list("record fields", |r| {
            let name = r.name("field name")?;
            let order = r.u16("field order")?;
            Ok((name, order, r.tipe(d)?))
        })?;
        Ok(Type::Record(fields, self.maybe("record extension", |r| r.name("extension"))?))
    }

    #[inline(never)]
    fn t_tuple(&mut self, d: u32) -> Result<Type> {
        let a = self.tipe(d)?;
        let b = self.tipe(d)?;
        let c = self.maybe("tuple third", |r| r.tipe(d))?;
        Ok(Type::Tuple(Box::new(a), Box::new(b), c.map(Box::new)))
    }

    #[inline(never)]
    fn t_alias(&mut self, d: u32) -> Result<Type> {
        let home = self.canonical()?;
        let name = self.name("alias name")?;
        let args = self.list("alias args", |r| Ok((r.name("alias param")?, r.tipe(d)?)))?;
        let body = match self.u8("alias type tag")? {
            0 => AliasType::Holey(Box::new(self.tipe(d)?)),
            1 => AliasType::Filled(Box::new(self.tipe(d)?)),
            t => return self.err(format!("alias type tag {t}")),
        };
        Ok(Type::Alias(home, name, args, body))
    }

    #[inline(never)]
    fn t_type_list(&mut self, d: u32) -> Result<Type> {
        let home = self.canonical()?;
        let name = self.name("type name")?;
        Ok(Type::Type(home, name, self.list("type args", |r| r.tipe(d))?))
    }

    #[inline(never)]
    fn t_type_inline(&mut self, d: u32, n: u8) -> Result<Type> {
        let home = self.canonical()?;
        let name = self.name("type name")?;
        let mut args = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            args.push(self.tipe(d)?);
        }
        Ok(Type::Type(home, name, args))
    }

    fn annotation(&mut self) -> Result<Annotation> {
        // `FreeVars = Map Name ()`: keys only.
        let free = self.list("free variables", |r| r.name("free variable"))?;
        Ok(Annotation { free, tipe: self.tipe(0)? })
    }

    fn union(&mut self) -> Result<Union> {
        let vars = self.list("union params", |r| r.name("union param"))?;
        let ctors = self.list("constructors", |r| {
            Ok(Ctor {
                name: r.name("constructor name")?,
                index: r.int("constructor index")?,
                arity: r.int("constructor arity")?,
                args: r.list("constructor args", |r| r.tipe(0))?,
            })
        })?;
        let num_alts = self.int("constructor count")?;
        let opts = self.u8("ctor opts")?;
        if opts > 2 {
            return self.err(format!("ctor opts {opts}"));
        }
        Ok(Union { vars, ctors, num_alts, opts })
    }

    fn alias(&mut self) -> Result<Alias> {
        let vars = self.list("alias params", |r| r.name("alias param"))?;
        Ok(Alias { vars, body: self.tipe(0)? })
    }

    fn interface(&mut self) -> Result<Interface> {
        let home = self.pkg()?;
        let values = self.list("values", |r| Ok((r.name("value name")?, r.annotation()?)))?;
        let unions = self.list("unions", |r| {
            let name = r.name("union name")?;
            let vis = match r.u8("union visibility")? {
                0 => UnionVis::Open,
                1 => UnionVis::Closed,
                2 => UnionVis::Private,
                t => return r.err(format!("union visibility {t}")),
            };
            Ok((name, vis, r.union()?))
        })?;
        let aliases = self.list("aliases", |r| {
            let name = r.name("alias name")?;
            let vis = match r.u8("alias visibility")? {
                0 => AliasVis::Public,
                1 => AliasVis::Private,
                t => return r.err(format!("alias visibility {t}")),
            };
            Ok((name, vis, r.alias()?))
        })?;
        let binops = self.list("binops", |r| {
            let op = r.name("operator")?;
            let func = r.name("operator function")?;
            let annotation = r.annotation()?;
            let assoc = match r.u8("associativity")? {
                0 => Assoc::Left,
                1 => Assoc::Non,
                2 => Assoc::Right,
                t => return r.err(format!("associativity {t}")),
            };
            let prec = r.int("precedence")?;
            Ok((op, Binop { func, annotation, assoc, prec }))
        })?;
        Ok(Interface { home, values, unions, aliases, binops })
    }

    fn dependency_interface(&mut self) -> Result<DependencyInterface> {
        match self.u8("dependency interface tag")? {
            0 => Ok(DependencyInterface::Public(self.interface()?)),
            1 => {
                let pkg = self.pkg()?;
                let unions =
                    self.list("private unions", |r| Ok((r.name("union name")?, r.union()?)))?;
                let aliases =
                    self.list("private aliases", |r| Ok((r.name("alias name")?, r.alias()?)))?;
                Ok(DependencyInterface::Private(pkg, unions, aliases))
            }
            t => self.err(format!("dependency interface tag {t}")),
        }
    }
}

/// Decodes a whole `.elmi` file. Trailing bytes are an error.
pub fn read_elmi(bytes: &[u8]) -> Result<Interface> {
    let mut r = Reader { buf: bytes, pos: 0 };
    let iface = r.interface()?;
    if r.pos != bytes.len() {
        return r.err("trailing bytes after the interface");
    }
    Ok(iface)
}

/// Decodes the interfaces of a package's `artifacts.dat`: module name → interface, and the
/// byte offset where the interface map ends (the object graph follows).
pub fn read_artifacts_ifaces(bytes: &[u8]) -> Result<(Vec<(String, DependencyInterface)>, usize)> {
    let mut r = Reader { buf: bytes, pos: 0 };
    let _fingerprints =
        r.list("fingerprints", |r| r.list("fingerprint", |r| Ok((r.pkg()?, r.version()?))))?;
    let ifaces =
        r.list("interfaces", |r| Ok((r.name("module name")?, r.dependency_interface()?)))?;
    Ok((ifaces, r.pos))
}

/// The byte range of every `Public` interface inside a package's `artifacts.dat`. Each range
/// is a complete `.elmi` body (an `Interface`), which tests use as `.elmi` samples.
pub fn public_interface_spans(bytes: &[u8]) -> Result<Vec<(String, std::ops::Range<usize>)>> {
    let mut r = Reader { buf: bytes, pos: 0 };
    let _ = r.list("fingerprints", |r| r.list("fingerprint", |r| Ok((r.pkg()?, r.version()?))))?;
    let entries = r.list("interfaces", |r| {
        let name = r.name("module name")?;
        let tag_at = r.pos;
        let dep = r.dependency_interface()?;
        Ok((name, tag_at + 1..r.pos, matches!(dep, DependencyInterface::Public(_))))
    })?;
    Ok(entries.into_iter().filter(|e| e.2).map(|(n, range, _)| (n, range)).collect())
}

/// How [`to_raw`] treats aliases.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aliases {
    /// Replace every alias by its expansion (Gate B's form).
    Expand,
    /// Keep alias applications as constructors named after the alias (`types_alias`).
    Keep,
}

fn con_name(home: &Canonical, name: &str) -> String {
    format!("{}:{}.{}", home.pkg.parity_name(), home.module, name)
}

/// Converts a decoded type to a [`RawType`] for normalization.
pub fn to_raw(t: &Type, aliases: Aliases) -> RawType {
    to_raw_in(t, aliases, &HashMap::new())
}

fn to_raw_in(t: &Type, aliases: Aliases, subst: &HashMap<String, RawType>) -> RawType {
    let go = |t: &Type| to_raw_in(t, aliases, subst);
    match t {
        Type::Lambda(a, b) => RawType::Fn(Box::new(go(a)), Box::new(go(b))),
        Type::Var(v) => subst.get(v).cloned().unwrap_or_else(|| RawType::Var(v.clone())),
        Type::Type(home, name, args) => {
            RawType::Con(con_name(home, name), args.iter().map(go).collect())
        }
        Type::Record(fields, ext) => {
            let fields = fields.iter().map(|(n, _, t)| (n.clone(), go(t))).collect();
            match ext
                .as_ref()
                .map(|e| subst.get(e).cloned().unwrap_or_else(|| RawType::Var(e.clone())))
            {
                None => RawType::Record(None, fields),
                Some(RawType::Var(e)) => RawType::Record(Some(e), fields),
                // An extension substituted by a record: merge the fields.
                Some(RawType::Record(e, mut more)) => {
                    more.extend(fields);
                    RawType::Record(e, more)
                }
                Some(_) => RawType::Record(ext.clone(), fields),
            }
        }
        Type::Unit => RawType::Unit,
        Type::Tuple(a, b, c) => {
            let mut items = vec![go(a), go(b)];
            items.extend(c.as_deref().map(go));
            RawType::Tuple(items)
        }
        Type::Alias(home, name, args, body) => match aliases {
            Aliases::Keep => {
                RawType::Con(con_name(home, name), args.iter().map(|(_, t)| go(t)).collect())
            }
            Aliases::Expand => match body {
                AliasType::Filled(t) => go(t),
                AliasType::Holey(t) => {
                    let inner: HashMap<String, RawType> =
                        args.iter().map(|(n, a)| (n.clone(), go(a))).collect();
                    to_raw_in(t, aliases, &inner)
                }
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_inline_arity_type_tag() {
        // TType with 1 inline argument: tag 8, home elm/core Maybe, name Maybe, arg TVar a.
        let mut b = vec![8u8];
        for s in ["elm", "core", "Maybe", "Maybe"] {
            b.push(s.len() as u8);
            b.extend_from_slice(s.as_bytes());
        }
        b.extend_from_slice(&[1, 1, b'a']);
        let mut r = Reader { buf: &b, pos: 0 };
        let t = r.tipe(0).unwrap();
        assert_eq!(r.pos, b.len());
        let raw = to_raw(&t, Aliases::Expand);
        assert_eq!(nuni_suite::normtype::normalize(&raw).to_string(), "elm/core:Maybe.Maybe t0");
    }

    #[test]
    fn rejects_absurd_counts_without_allocating() {
        let mut b = vec![0u8; 0];
        b.extend_from_slice(&i64::MAX.to_be_bytes());
        let mut r = Reader { buf: &b, pos: 0 };
        let e = r.list("things", |r| r.u8("x")).unwrap_err();
        assert_eq!(e.offset, 0);
        let neg = (-1i64).to_be_bytes();
        assert!(Reader { buf: &neg, pos: 0 }.count("n").is_err());
    }

    fn core(module: &str) -> Canonical {
        Canonical {
            pkg: PkgName { author: "elm".into(), project: "core".into() },
            module: module.into(),
        }
    }

    #[test]
    fn expands_holey_and_filled_aliases() {
        let int = Type::Type(core("Basics"), "Int".into(), vec![]);
        // type alias Pair a = ( a, a ), used as Pair Int: Holey body mentions `a`.
        let pair = Type::Alias(
            core("M"),
            "Pair".into(),
            vec![("a".into(), int.clone())],
            AliasType::Holey(Box::new(Type::Tuple(
                Box::new(Type::Var("a".into())),
                Box::new(Type::Var("a".into())),
                None,
            ))),
        );
        let expanded = nuni_suite::normtype::normalize(&to_raw(&pair, Aliases::Expand)).to_string();
        assert_eq!(expanded, "(elm/core:Basics.Int, elm/core:Basics.Int)");
        let kept = nuni_suite::normtype::normalize(&to_raw(&pair, Aliases::Keep)).to_string();
        assert_eq!(kept, "elm/core:M.Pair elm/core:Basics.Int");
        // Filled: the body is already instantiated; the args are not substituted again.
        let filled = Type::Alias(
            core("M"),
            "F".into(),
            vec![("a".into(), Type::Unit)],
            AliasType::Filled(Box::new(Type::Var("b".into()))),
        );
        assert_eq!(
            nuni_suite::normtype::normalize(&to_raw(&filled, Aliases::Expand)).to_string(),
            "t0"
        );
    }

    #[test]
    fn expanding_an_extension_variable_merges_record_fields() {
        // type alias Named r = { r | name : String }, used as Named { age : Int }.
        let int = Type::Type(core("Basics"), "Int".into(), vec![]);
        let string = Type::Type(core("String"), "String".into(), vec![]);
        let named = Type::Alias(
            core("M"),
            "Named".into(),
            vec![("r".into(), Type::Record(vec![("age".into(), 0, int)], None))],
            AliasType::Holey(Box::new(Type::Record(
                vec![("name".into(), 0, string)],
                Some("r".into()),
            ))),
        );
        assert_eq!(
            nuni_suite::normtype::normalize(&to_raw(&named, Aliases::Expand)).to_string(),
            "{ age : elm/core:Basics.Int, name : elm/core:String.String }"
        );
    }

    /// An `.elmi` whose only value has type `() -> () -> … -> ()` with `lambdas` arrows: a
    /// term of depth `lambdas + 1` (every arrow nests in the argument position).
    fn deep_elmi(lambdas: usize) -> Vec<u8> {
        let mut b = Vec::new();
        for s in ["author", "project"] {
            b.push(s.len() as u8);
            b.extend_from_slice(s.as_bytes());
        }
        b.extend_from_slice(&1i64.to_be_bytes()); // one value
        b.extend_from_slice(&[1, b'x']);
        b.extend_from_slice(&0i64.to_be_bytes()); // no free variables
        b.extend(std::iter::repeat_n(0u8, lambdas)); // TLambda tags, left-nested
        b.extend(std::iter::repeat_n(3u8, lambdas + 1)); // TUnit leaves
        for _ in 0..3 {
            b.extend_from_slice(&0i64.to_be_bytes()); // no unions, aliases, binops
        }
        b
    }

    #[test]
    fn deepest_allowed_type_decodes_normalizes_and_prints() {
        nuni_base::on_big_stack(|| {
            let deepest = deep_elmi(MAX_TYPE_DEPTH as usize - 1);
            let iface = read_elmi(&deepest).expect("depth 10,000 is allowed");
            let t =
                nuni_suite::normtype::normalize(&to_raw(&iface.values[0].1.tipe, Aliases::Expand));
            let printed = t.to_string();
            assert!(printed.starts_with("((((") && printed.ends_with("-> ()"));
            let e = read_elmi(&deep_elmi(MAX_TYPE_DEPTH as usize)).unwrap_err();
            assert!(e.what.contains("deeper than"), "{e}");
        });
    }

    #[test]
    fn elmi_truncations_and_trailing_bytes_are_errors() {
        let Some(dir) = crate::elm_package_dir("elm", "core", "1.0.5") else {
            assert!(
                !crate::oracle_required_env(),
                "NUNI_REQUIRE_ORACLE=1 but elm/core 1.0.5 is not installed"
            );
            eprintln!("SKIPPED: elm/core 1.0.5 not installed");
            return;
        };
        let bytes = std::fs::read(dir.join("artifacts.dat")).expect("artifacts.dat");
        let spans = public_interface_spans(&bytes).unwrap();
        assert!(spans.len() >= 17);
        nuni_base::on_big_stack(|| {
            for (module, range) in &spans {
                let elmi = &bytes[range.clone()];
                read_elmi(elmi).unwrap_or_else(|e| panic!("{module}: {e}"));
                for cut in (0..elmi.len()).step_by(13) {
                    assert!(
                        read_elmi(&elmi[..cut]).is_err(),
                        "{module}: truncation at {cut} decoded"
                    );
                }
                let mut trailing = elmi.to_vec();
                trailing.push(0);
                assert!(read_elmi(&trailing).is_err(), "{module}: trailing byte accepted");
            }
        });
    }

    #[test]
    fn app_package_prints_as_app() {
        let p = PkgName { author: "author".into(), project: "project".into() };
        assert_eq!(p.parity_name(), "app");
        let q = PkgName { author: "elm".into(), project: "core".into() };
        assert_eq!(q.parity_name(), "elm/core");
    }
}
