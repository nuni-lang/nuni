//! The imported names in scope (`Canonicalize/Environment/Foreign.hs`): per namespace, the
//! unqualified names that imports expose and the qualified ones, each to every item it may
//! mean. A name meaning two different items is ambiguous only where it is used
//! (`Environment.hs` `findType` and friends). The module's own declarations are looked up
//! first by the canonicalizer: they override imported names, as Elm's `Map.union` and
//! `Map.insert` in `Environment/Local.hs` do.
//!
//! Elm builds the whole scope per module; here an import keeps only its interface, prefix and
//! the entries its `exposing` list names (a flat sorted list), and a use is resolved when it
//! is looked up, by binary search in the interfaces' sorted `by_name`. Importing costs
//! O(imports + exposing entries), not O(imported names), per module (milestone 3 guard).
//! A lookup replays the imports in order, which keeps Elm's order rule: an explicitly exposed
//! type or operator (`Map.insert`) replaces the meanings earlier imports gave the name, and
//! later imports add to it again (`Map.union`).

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ModuleId, Symbol};
use nuni_ir::{Assoc, GlobalRef, Interface, ItemKind, ItemRef, Visibility};

/// What a name means in one namespace.
pub(crate) enum Lookup {
    /// One item.
    Found(GlobalRef),
    /// Several items (from different modules).
    Ambiguous(Vec<GlobalRef>),
    /// Nothing.
    Missing,
}

/// A namespace of imported names.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Ns {
    Values,
    Types,
    Ctors,
    Classes,
}

/// Whether `item` of `iface` is named in `ns`: a record alias is a type and a constructor.
fn in_ns(iface: &Interface, item: ItemRef, ns: Ns) -> bool {
    match (item.kind(), ns) {
        (ItemKind::Value | ItemKind::Method, Ns::Values) | (ItemKind::Ctor, Ns::Ctors) => true,
        (ItemKind::Union | ItemKind::Alias, Ns::Types) | (ItemKind::Class, Ns::Classes) => true,
        (ItemKind::Alias, Ns::Ctors) => {
            iface.aliases[item.index() as usize].record_fields.is_some()
        }
        _ => false,
    }
}

/// The items `iface` exports under `name`.
fn named(iface: &Interface, name: Symbol) -> impl Iterator<Item = ItemRef> + '_ {
    let at = iface.by_name.partition_point(|(s, _)| *s < name);
    iface.by_name[at..].iter().take_while(move |(s, _)| *s == name).map(|&(_, r)| r)
}

/// Every name `iface` exports in `ns`.
fn all(iface: &Interface, ns: Ns) -> impl Iterator<Item = Symbol> + '_ {
    iface.by_name.iter().filter(move |e| in_ns(iface, e.1, ns)).map(|e| e.0)
}

/// The meanings gathered for one name, in import order, without allocating unless a second
/// distinct meaning appears.
struct Meanings<T> {
    first: Option<T>,
    rest: Vec<T>,
}

impl<T: Copy + PartialEq> Meanings<T> {
    fn new() -> Self {
        Meanings { first: None, rest: Vec::new() }
    }

    /// Adds a meaning (`addExposed`, a union of homes).
    fn add(&mut self, x: T) {
        match self.first {
            None => self.first = Some(x),
            Some(f) if f == x || self.rest.contains(&x) => {}
            Some(_) => self.rest.push(x),
        }
    }

    /// Replaces every meaning (`Map.insert`).
    fn set(&mut self, x: T) {
        self.first = Some(x);
        self.rest.clear();
    }
}

impl Meanings<GlobalRef> {
    fn lookup(self) -> Lookup {
        match self.first {
            None => Lookup::Missing,
            Some(g) if self.rest.is_empty() => Lookup::Found(g),
            Some(g) => {
                let mut all = self.rest;
                all.insert(0, g);
                Lookup::Ambiguous(all)
            }
        }
    }
}

/// An imported operator.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Binop {
    /// The module that declares it.
    pub module: ModuleId,
    /// Its function.
    pub func: GlobalRef,
    pub assoc: Assoc,
    pub prec: u8,
}

/// What an operator means.
#[derive(Clone, Copy)]
pub(crate) enum BinopLookup {
    Found(Binop),
    /// Operators of two different modules.
    Ambiguous,
    Missing,
}

/// The operator `iface.binops[i]` of `module`.
fn binop(module: ModuleId, iface: &Interface, i: usize) -> Binop {
    let b = &iface.binops[i];
    let func = GlobalRef { module, item: b.func };
    Binop { module, func, assoc: b.assoc, prec: b.prec }
}

/// A name in an `exposing` list (an import's or the module's own).
#[derive(Clone, Copy)]
pub(crate) enum Exposed {
    /// `name`.
    Lower(Symbol),
    /// `Name` or, when `open`, `Name(..)`.
    Upper { name: Symbol, open: bool },
    /// `(op)`.
    Operator(Symbol),
}

/// Why an `exposing` entry of an import is wrong (`Foreign.hs` `addExposedValue`).
pub(crate) enum ImportProblem {
    /// The module exposes no such name.
    NotFound,
    /// `exposing (Ctor)`: a constructor named as if it were a type, of this union.
    CtorByName(Symbol),
    /// `exposing (Alias(..))`.
    OpenAlias,
    /// `exposing (method)`: a method named as if it were a value, of this class.
    MethodByName(Symbol),
    /// `exposing (Class(..))` of a class exposed without its methods, of this name.
    ClosedClass(Symbol),
}

/// One import.
struct Import<'a> {
    module: ModuleId,
    iface: &'a Interface,
    prefix: Option<Symbol>,
    /// `exposing (..)`.
    open: bool,
}

/// What an explicitly exposed entry does to a name.
#[derive(Clone, Copy)]
enum Act {
    Add(GlobalRef),
    Set(GlobalRef),
    SetBinop(Binop),
}

/// An explicitly exposed name: (namespace or `None` for operators, name, import index, order
/// within the import), then what it does.
type Entry = ((Option<Ns>, Symbol, u32, u32), Act);

/// What a module's imports bring into scope.
pub(crate) struct Foreign<'a> {
    imports: Vec<Import<'a>>,
    /// The explicitly exposed names of every import, sorted by their key once all are added.
    explicit: Vec<Entry>,
    /// The operators of every `exposing (..)` import, by (operator, import index), sorted once
    /// all are added: interfaces declare few, so a use is one binary search.
    open_binops: Vec<((Symbol, u32), Binop)>,
    /// Every operator in scope, resolved by [`Foreign::finish`], sorted by operator.
    ops: Vec<(Symbol, BinopLookup)>,
    /// The imported interfaces.
    pub interfaces: HashMap<ModuleId, &'a Interface>,
}

impl<'a> Foreign<'a> {
    /// The scope before any import: only the built-in `List` type (`Foreign.hs:62-64`).
    pub(crate) fn new() -> Self {
        Foreign {
            imports: Vec::new(),
            explicit: Vec::new(),
            open_binops: Vec::new(),
            ops: Vec::new(),
            interfaces: HashMap::default(),
        }
    }

    /// Adds one import of `module` (`addImport`): every importable name under `prefix`, and
    /// unqualified either all of them (`open`) or the `exposing` entries, each of which may
    /// be wrong. [`Foreign::finish`] must run after the last import, before any lookup.
    pub(crate) fn import(
        &mut self,
        module: ModuleId,
        iface: &'a Interface,
        prefix: Option<Symbol>,
        open: bool,
        exposing: &[Exposed],
    ) -> Vec<(usize, ImportProblem)> {
        self.interfaces.insert(module, iface);
        let at = self.imports.len() as u32;
        self.imports.push(Import { module, iface, prefix, open });
        if open {
            for (i, b) in iface.binops.iter().enumerate() {
                self.open_binops.push(((b.name, at), binop(module, iface, i)));
            }
        }
        let mut problems = Vec::new();
        for (k, e) in exposing.iter().enumerate() {
            if let Err(p) = self.expose(at, module, iface, e) {
                problems.push((k, p));
            }
        }
        problems
    }

    /// Sorts the explicit entries for lookup (stable: within an import, in written order).
    pub(crate) fn finish(&mut self) {
        self.explicit.sort_by_key(|e| e.0);
        self.open_binops.sort_by_key(|e| e.0);
        // The operators in scope are the interfaces' few: resolve each once.
        let mut names: Vec<Symbol> = self.open_binops.iter().map(|e| e.0.0).collect();
        names.extend(self.explicit.iter().filter(|e| e.0.0.is_none()).map(|e| e.0.1));
        names.sort_unstable();
        names.dedup();
        self.ops = names.into_iter().map(|op| (op, self.resolve_binop(op))).collect();
    }

    fn entry(&mut self, ns: Option<Ns>, name: Symbol, import: u32, act: Act) {
        let seq = self.explicit.len() as u32;
        self.explicit.push(((ns, name, import, seq), act));
    }

    fn expose(
        &mut self,
        at: u32,
        module: ModuleId,
        iface: &Interface,
        e: &Exposed,
    ) -> Result<(), ImportProblem> {
        let g = |item| GlobalRef { module, item };
        let find = |name: Symbol, kinds: &[ItemKind]| {
            named(iface, name).find(|r| kinds.contains(&r.kind()))
        };
        match *e {
            Exposed::Lower(name) => match find(name, &[ItemKind::Value, ItemKind::Method]) {
                Some(item) if item.kind() == ItemKind::Method => {
                    let class = iface.methods[item.index() as usize].class;
                    Err(ImportProblem::MethodByName(iface.classes[class as usize].name))
                }
                Some(item) => {
                    self.entry(Some(Ns::Values), name, at, Act::Add(g(item)));
                    Ok(())
                }
                None => Err(ImportProblem::NotFound),
            },
            Exposed::Upper { name, open } => {
                match find(name, &[ItemKind::Union, ItemKind::Alias]) {
                    Some(item) if item.kind() == ItemKind::Union => {
                        self.entry(Some(Ns::Types), name, at, Act::Set(g(item)));
                        if open {
                            // A closed union's constructors are not importable: `T(..)` of
                            // one brings none (`I.toPublicUnion`).
                            let u = &iface.unions[item.index() as usize];
                            if u.visibility == Visibility::Open {
                                for &c in &u.ctors {
                                    let ctor = g(ItemRef::new(ItemKind::Ctor, c));
                                    let cname = iface.ctors[c as usize].name;
                                    self.entry(Some(Ns::Ctors), cname, at, Act::Add(ctor));
                                }
                            }
                        }
                        Ok(())
                    }
                    Some(_) if open => Err(ImportProblem::OpenAlias),
                    Some(item) => {
                        self.entry(Some(Ns::Types), name, at, Act::Set(g(item)));
                        if iface.aliases[item.index() as usize].record_fields.is_some() {
                            self.entry(Some(Ns::Ctors), name, at, Act::Add(g(item)));
                        }
                        Ok(())
                    }
                    None => match find(name, &[ItemKind::Class, ItemKind::Ctor]) {
                        Some(item) if item.kind() == ItemKind::Class => {
                            self.entry(Some(Ns::Classes), name, at, Act::Set(g(item)));
                            if !open {
                                return Ok(());
                            }
                            let c = &iface.classes[item.index() as usize];
                            if c.visibility != Visibility::Open {
                                return Err(ImportProblem::ClosedClass(name));
                            }
                            for &m in &c.methods {
                                let method = g(ItemRef::new(ItemKind::Method, m));
                                let mname = iface.methods[m as usize].name;
                                self.entry(Some(Ns::Values), mname, at, Act::Add(method));
                            }
                            Ok(())
                        }
                        Some(c) if !open => {
                            let ctor = &iface.ctors[c.index() as usize];
                            Err(ImportProblem::CtorByName(iface.unions[ctor.union as usize].name))
                        }
                        _ => Err(ImportProblem::NotFound),
                    },
                }
            }
            Exposed::Operator(op) => match iface.binops.iter().position(|b| b.name == op) {
                Some(i) => {
                    self.entry(None, op, at, Act::SetBinop(binop(module, iface, i)));
                    Ok(())
                }
                None => Err(ImportProblem::NotFound),
            },
        }
    }

    /// The explicit entries for `(ns, name)`, in import order.
    fn explicit(&self, ns: Option<Ns>, name: Symbol) -> &[Entry] {
        let lo = self.explicit.partition_point(|e| (e.0.0, e.0.1) < (ns, name));
        let hi = lo + self.explicit[lo..].partition_point(|e| (e.0.0, e.0.1) == (ns, name));
        &self.explicit[lo..hi]
    }

    /// An unqualified name: the imports replayed in order, each adding what `exposing (..)`
    /// brings and then applying its explicit entries.
    pub(crate) fn exposed(&self, ns: Ns, name: Symbol) -> Lookup {
        let mut m = Meanings::new();
        if ns == Ns::Types && name == Symbol::LIST {
            m.add(GlobalRef::LIST);
        }
        let mut explicit = self.explicit(Some(ns), name).iter().peekable();
        for (k, imp) in self.imports.iter().enumerate() {
            if imp.open {
                for item in named(imp.iface, name).filter(|&r| in_ns(imp.iface, r, ns)) {
                    m.add(GlobalRef { module: imp.module, item });
                }
            }
            while let Some(&&((.., i, _), act)) = explicit.peek() {
                if i as usize != k {
                    break;
                }
                match act {
                    Act::Add(g) => m.add(g),
                    Act::Set(g) => m.set(g),
                    Act::SetBinop(_) => {}
                }
                explicit.next();
            }
        }
        m.lookup()
    }

    /// `Prefix.name`: every import under that prefix, whatever it exposes.
    pub(crate) fn qualified(&self, ns: Ns, prefix: Symbol, name: Symbol) -> Lookup {
        let mut m = Meanings::new();
        for imp in self.imports.iter().filter(|i| i.prefix == Some(prefix)) {
            for item in named(imp.iface, name).filter(|&r| in_ns(imp.iface, r, ns)) {
                m.add(GlobalRef { module: imp.module, item });
            }
        }
        m.lookup()
    }

    /// Every name of `ns` in scope unqualified, to suggest one.
    pub(crate) fn all_exposed(&self, ns: Ns) -> impl Iterator<Item = Symbol> + '_ {
        let open = self.imports.iter().filter(|i| i.open).flat_map(move |i| all(i.iface, ns));
        open.chain(self.explicit.iter().filter(move |e| e.0.0 == Some(ns)).map(|e| e.0.1))
    }

    /// Every name of `ns` in scope after `prefix`, or `None` if nothing is imported by it.
    pub(crate) fn all_qualified(&self, ns: Ns, prefix: Symbol) -> Option<Vec<Symbol>> {
        let mut under = self.imports.iter().filter(|i| i.prefix == Some(prefix)).peekable();
        under.peek()?;
        Some(under.flat_map(|i| all(i.iface, ns)).collect())
    }

    /// The prefixes after which `name` is in scope, in import order.
    pub(crate) fn prefixes_of(&self, ns: Ns, name: Symbol) -> Vec<Symbol> {
        let has = |i: &&Import<'_>| named(i.iface, name).any(|r| in_ns(i.iface, r, ns));
        self.imports.iter().filter(has).filter_map(|i| i.prefix).collect()
    }

    /// Every prefix of an import.
    pub(crate) fn prefixes(&self) -> impl Iterator<Item = Symbol> + '_ {
        self.imports.iter().filter_map(|i| i.prefix)
    }

    /// What an operator means (resolved by [`Foreign::finish`]).
    pub(crate) fn binop(&self, op: Symbol) -> BinopLookup {
        match self.ops.binary_search_by_key(&op, |e| e.0) {
            Ok(k) => self.ops[k].1,
            Err(_) => BinopLookup::Missing,
        }
    }

    /// An operator: every `exposing (..)` import's, then explicit `(op)` entries replace them.
    fn resolve_binop(&self, op: Symbol) -> BinopLookup {
        let mut m = Meanings::new();
        // Both lists are in import order; within one import, `exposing (..)` comes first.
        let lo = self.open_binops.partition_point(|e| e.0.0 < op);
        let open = &self.open_binops[lo..];
        let open = &open[..open.partition_point(|e| e.0.0 == op)];
        let (mut a, mut b) = (open.iter().peekable(), self.explicit(None, op).iter().peekable());
        loop {
            match (a.peek(), b.peek()) {
                (Some(&&((_, i), x)), e) if e.is_none_or(|e| i <= e.0.2) => {
                    m.add(x);
                    a.next();
                }
                (_, Some(&&(_, act))) => {
                    if let Act::SetBinop(x) = act {
                        m.set(x);
                    }
                    b.next();
                }
                (None, None) => break,
                (Some(_), None) => unreachable!("the first arm takes it"),
            }
        }
        match m.first {
            None => BinopLookup::Missing,
            // One module may export it through several imports.
            Some(b) if m.rest.iter().all(|r| r.module == b.module) => BinopLookup::Found(b),
            Some(_) => BinopLookup::Ambiguous,
        }
    }
}

#[cfg(test)]
mod tests {
    //! The order rule against Elm's `Foreign.hs`: `exposing (..)` adds every operator and
    //! value by home (`addExposed`, line 119); an explicit `(op)` replaces (`Map.insert`, line
    //! 270); an explicit value adds (`addExposedValue`).

    use super::*;
    use nuni_ir::{IBinop, IValue, ModuleName, Scheme, TypeId};

    const OP: Symbol = Symbol::from_raw(9_001);
    const V: Symbol = Symbol::from_raw(9_002);

    /// A module exporting the operator `OP` (for value 0) and the value `V`.
    fn iface(module: u32) -> Interface {
        let name = Symbol::from_raw(9_100 + module);
        Interface {
            values: vec![IValue {
                name: V,
                scheme: Scheme { ty: TypeId(0), ..Scheme::default() },
                exposed: true,
            }],
            binops: vec![IBinop {
                name: OP,
                func: ItemRef::new(ItemKind::Value, 0),
                assoc: Assoc::Left,
                prec: 5,
            }],
            by_name: vec![(V, ItemRef::new(ItemKind::Value, 0))],
            ..Interface::empty(
                ModuleId(module),
                ModuleName { author: name, project: name, module: name },
            )
        }
    }

    /// The home module an operator lookup lands in, `Some(None)` if ambiguous.
    fn op_home(f: &Foreign<'_>) -> Option<Option<u32>> {
        match f.binop(OP) {
            BinopLookup::Found(b) => Some(Some(b.module.0)),
            BinopLookup::Ambiguous => Some(None),
            BinopLookup::Missing => None,
        }
    }

    #[test]
    fn exposing_all_of_two_homes_is_ambiguous() {
        let (a, b) = (iface(1), iface(2));
        let mut f = Foreign::new();
        f.import(a.module, &a, None, true, &[]);
        f.import(b.module, &b, None, true, &[]);
        f.finish();
        assert_eq!(op_home(&f), Some(None));
        assert!(matches!(f.exposed(Ns::Values, V), Lookup::Ambiguous(_)));
    }

    #[test]
    fn an_explicit_operator_replaces_earlier_imports_only() {
        let (a, b) = (iface(1), iface(2));
        let mut f = Foreign::new();
        f.import(a.module, &a, None, true, &[]);
        f.import(b.module, &b, None, false, &[Exposed::Operator(OP), Exposed::Lower(V)]);
        f.finish();
        assert_eq!(op_home(&f), Some(Some(2)), "`(op)` replaces");
        assert!(matches!(f.exposed(Ns::Values, V), Lookup::Ambiguous(_)), "a value adds");

        // A later `exposing (..)` adds to it again.
        let mut f = Foreign::new();
        f.import(b.module, &b, None, false, &[Exposed::Operator(OP)]);
        f.import(a.module, &a, None, true, &[]);
        f.finish();
        assert_eq!(op_home(&f), Some(None));
    }

    #[test]
    fn one_home_through_two_imports_is_not_ambiguous() {
        let a = iface(1);
        let mut f = Foreign::new();
        f.import(a.module, &a, None, true, &[]);
        f.import(a.module, &a, Some(V), false, &[Exposed::Operator(OP)]);
        f.finish();
        assert_eq!(op_home(&f), Some(Some(1)));
        assert!(matches!(f.exposed(Ns::Values, V), Lookup::Found(_)));
        assert!(matches!(f.qualified(Ns::Values, V, V), Lookup::Found(_)));
        assert!(matches!(f.exposed(Ns::Types, Symbol::LIST), Lookup::Found(GlobalRef::LIST)));
    }
}
