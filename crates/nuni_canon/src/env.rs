//! The imported names in scope: per namespace, the unqualified names that imports expose and the
//! qualified ones, each to every item it may mean. A name meaning two different items is ambiguous
//! only where it is used. The module's own declarations are looked up first by the canonicalizer:
//! they override imported names.
//!
//! No scope is built per module: an import keeps only its interface, prefix and the entries its
//! `exposing` list names (a flat sorted list), and a use is resolved when it is looked up, by
//! binary search in the interfaces' sorted `by_name`. Importing costs O(imports + exposing
//! entries), not O(imported names), per module. A lookup replays the imports in order, which keeps
//! the order rule: an explicitly exposed type or operator (`Map.insert`) replaces the meanings
//! earlier imports gave the name, and later imports add to it again (`Map.union`).

use std::cell::Cell;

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

/// Why an `exposing` entry of an import is wrong.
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
    /// Whether the module writes it, and does not get it as every module does.
    written: bool,
}

/// How near a name is that means something without its module: one of a nearer import hides the others, so what a module gains
/// that is imported with `exposing (..)`, or by every module, takes no name away from what is written.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// In an `exposing` list.
    Named,
    /// Of an `exposing (..)`.
    Open,
    /// Of an import that every module gets.
    Default,
}

impl Import<'_> {
    fn rank(&self, named: bool) -> Rank {
        match (self.written, named) {
            (false, _) => Rank::Default,
            (true, true) => Rank::Named,
            (true, false) => Rank::Open,
        }
    }
}

/// What the nearest imports that have a name give it.
struct Nearest<T> {
    rank: Rank,
    meanings: Meanings<T>,
}

impl<T: Copy + PartialEq> Nearest<T> {
    fn new() -> Self {
        Nearest { rank: Rank::Default, meanings: Meanings::new() }
    }

    fn add(&mut self, rank: Rank, x: T) {
        if rank < self.rank {
            *self = Nearest { rank, meanings: Meanings::new() };
        }
        if rank == self.rank {
            self.meanings.add(x);
        }
    }
}

/// What an explicitly exposed entry is.
#[derive(Clone, Copy)]
enum Act {
    Item(GlobalRef),
    Binop(Binop),
}

/// An explicitly exposed name: (namespace or `None` for operators, name, import index, order
/// within the import), then what it does, and its place in the `exposing` list.
type Entry = ((Option<Ns>, Symbol, u32, u32), Act, u32);

/// What of an import was used so far: names after its prefix, names of its `exposing (..)`, and each entry of its list.
#[derive(Default)]
struct Uses {
    prefix: Cell<bool>,
    open: Cell<bool>,
    list: Vec<Cell<bool>>,
}

/// What an import that is written brings and nothing uses.
pub(crate) enum Unused {
    /// All of it.
    Import,
    /// What `exposing (..)` exposes.
    Open,
    /// These places of its `exposing` list.
    Entries(Vec<usize>),
}

/// What a module's imports bring into scope.
pub(crate) struct Foreign<'a> {
    imports: Vec<Import<'a>>,
    /// Of each import.
    uses: Vec<Uses>,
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
    /// The scope before any import: only the built-in `List` type.
    pub(crate) fn new() -> Self {
        Foreign {
            imports: Vec::new(),
            uses: Vec::new(),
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
        written: bool,
        exposing: &[Exposed],
    ) -> Vec<(usize, ImportProblem)> {
        self.interfaces.insert(module, iface);
        let at = self.imports.len() as u32;
        self.imports.push(Import { module, iface, prefix, open, written });
        self.uses.push(Uses { list: vec![Cell::new(false); exposing.len()], ..Uses::default() });
        if open {
            for (i, b) in iface.binops.iter().enumerate() {
                self.open_binops.push(((b.name, at), binop(module, iface, i)));
            }
        }
        let mut problems = Vec::new();
        for (k, e) in exposing.iter().enumerate() {
            let from = self.explicit.len();
            if let Err(p) = self.expose(at, module, iface, e) {
                problems.push((k, p));
            }
            for entry in &mut self.explicit[from..] {
                entry.2 = k as u32;
            }
        }
        problems
    }

    /// What the `at`th import brings that no lookup found.
    pub(crate) fn unused(&self, at: usize) -> Option<Unused> {
        let uses = &self.uses[at];
        let unused: Vec<usize> = (0..uses.list.len()).filter(|&k| !uses.list[k].get()).collect();
        let list = unused.len() < uses.list.len();
        if !uses.prefix.get() && !uses.open.get() && !list {
            return Some(Unused::Import);
        }
        if self.imports[at].open && !uses.open.get() {
            return Some(Unused::Open);
        }
        (!unused.is_empty()).then_some(Unused::Entries(unused))
    }

    /// How many imports were added.
    pub(crate) fn len(&self) -> usize {
        self.imports.len()
    }

    /// Notes that the entries for `(ns, name)` that mean `is` were used, or else what `exposing (..)` gives it.
    fn note(&self, ns: Option<Ns>, name: Symbol, is: impl Fn(&Act) -> bool, opens: impl Fn(&Import<'_>) -> bool) {
        let mut listed = false;
        for &((.., i, _), ref act, k) in self.explicit(ns, name) {
            if is(act) && self.imports[i as usize].written {
                self.uses[i as usize].list[k as usize].set(true);
                listed = true;
            }
        }
        if !listed {
            let opened = self.imports.iter().zip(&self.uses).filter(|(i, _)| i.open && opens(i));
            opened.for_each(|(_, uses)| uses.open.set(true));
        }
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
        self.explicit.push(((ns, name, import, seq), act, 0));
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
                    self.entry(Some(Ns::Values), name, at, Act::Item(g(item)));
                    Ok(())
                }
                None => Err(ImportProblem::NotFound),
            },
            Exposed::Upper { name, open } => {
                match find(name, &[ItemKind::Union, ItemKind::Alias]) {
                    Some(item) if item.kind() == ItemKind::Union => {
                        self.entry(Some(Ns::Types), name, at, Act::Item(g(item)));
                        if open {
                            // A closed union's constructors are not importable: `T(..)` of
                            // one brings none (`I.toPublicUnion`).
                            let u = &iface.unions[item.index() as usize];
                            if u.visibility == Visibility::Open {
                                for &c in &u.ctors {
                                    let ctor = g(ItemRef::new(ItemKind::Ctor, c));
                                    let cname = iface.ctors[c as usize].name;
                                    self.entry(Some(Ns::Ctors), cname, at, Act::Item(ctor));
                                }
                            }
                        }
                        Ok(())
                    }
                    Some(_) if open => Err(ImportProblem::OpenAlias),
                    Some(item) => {
                        self.entry(Some(Ns::Types), name, at, Act::Item(g(item)));
                        if iface.aliases[item.index() as usize].record_fields.is_some() {
                            self.entry(Some(Ns::Ctors), name, at, Act::Item(g(item)));
                        }
                        Ok(())
                    }
                    None => match find(name, &[ItemKind::Class, ItemKind::Ctor]) {
                        Some(item) if item.kind() == ItemKind::Class => {
                            self.entry(Some(Ns::Classes), name, at, Act::Item(g(item)));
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
                                self.entry(Some(Ns::Values), mname, at, Act::Item(method));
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
                    self.entry(None, op, at, Act::Binop(binop(module, iface, i)));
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

    /// An unqualified name, by the nearest imports that have it.
    pub(crate) fn exposed(&self, ns: Ns, name: Symbol) -> Lookup {
        if ns == Ns::Types && name == Symbol::LIST {
            return Lookup::Found(GlobalRef::LIST);
        }
        let mut m = Nearest::new();
        for &((.., i, _), act, _) in self.explicit(Some(ns), name) {
            if let Act::Item(g) = act {
                m.add(self.imports[i as usize].rank(true), g);
            }
        }
        for imp in self.imports.iter().filter(|i| i.open) {
            for item in named(imp.iface, name).filter(|&r| in_ns(imp.iface, r, ns)) {
                m.add(imp.rank(false), GlobalRef { module: imp.module, item });
            }
        }
        let found = m.meanings.lookup();
        if let Lookup::Found(g) = found {
            let same = |act: &Act| matches!(act, Act::Item(x) if *x == g);
            self.note(Some(ns), name, same, |i| i.module == g.module && named(i.iface, name).any(|r| r == g.item));
        }
        found
    }

    /// The imports under `prefix`: those that are written, or else those every module has. So a module imported by such a
    /// name takes all of it, and what it gains later cannot change what a name of the other means.
    fn under(&self, prefix: Symbol) -> impl Iterator<Item = &Import<'a>> + '_ {
        let written = self.imports.iter().any(|i| i.prefix == Some(prefix) && i.written);
        self.imports.iter().filter(move |i| i.prefix == Some(prefix) && i.written == written)
    }

    /// `Prefix.name`: every import under that prefix, whatever it exposes.
    pub(crate) fn qualified(&self, ns: Ns, prefix: Symbol, name: Symbol) -> Lookup {
        let mut m = Nearest::new();
        for imp in self.under(prefix) {
            for item in named(imp.iface, name).filter(|&r| in_ns(imp.iface, r, ns)) {
                m.add(imp.rank(false), GlobalRef { module: imp.module, item });
            }
        }
        let found = m.meanings.lookup();
        if let Lookup::Found(g) = found {
            for (_, uses) in self.imports.iter().zip(&self.uses).filter(|(i, _)| i.prefix == Some(prefix) && i.module == g.module) {
                uses.prefix.set(true);
            }
        }
        found
    }

    /// Every name of `ns` in scope unqualified, to suggest one.
    pub(crate) fn all_exposed(&self, ns: Ns) -> impl Iterator<Item = Symbol> + '_ {
        let open = self.imports.iter().filter(|i| i.open).flat_map(move |i| all(i.iface, ns));
        open.chain(self.explicit.iter().filter(move |e| e.0.0 == Some(ns)).map(|e| e.0.1))
    }

    /// Every name of `ns` in scope after `prefix`, or `None` if nothing is imported by it.
    pub(crate) fn all_qualified(&self, ns: Ns, prefix: Symbol) -> Option<Vec<Symbol>> {
        let mut under = self.under(prefix).peekable();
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
        let Ok(k) = self.ops.binary_search_by_key(&op, |e| e.0) else { return BinopLookup::Missing };
        let found = self.ops[k].1;
        if let BinopLookup::Found(b) = found {
            let same = |act: &Act| matches!(act, Act::Binop(x) if x.module == b.module);
            self.note(None, op, same, |i| i.module == b.module);
        }
        found
    }

    /// An operator, by the nearest imports that have it.
    fn resolve_binop(&self, op: Symbol) -> BinopLookup {
        let mut m = Nearest::new();
        for &((.., i, _), act, _) in self.explicit(None, op) {
            if let Act::Binop(x) = act {
                m.add(self.imports[i as usize].rank(true), x);
            }
        }
        let lo = self.open_binops.partition_point(|e| e.0.0 < op);
        for &((_, i), x) in self.open_binops[lo..].iter().take_while(|e| e.0.0 == op) {
            m.add(self.imports[i as usize].rank(false), x);
        }
        let m = m.meanings;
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
        f.import(a.module, &a, None, true, true, &[]);
        f.import(b.module, &b, None, true, true, &[]);
        f.finish();
        assert_eq!(op_home(&f), Some(None));
        assert!(matches!(f.exposed(Ns::Values, V), Lookup::Ambiguous(_)));
    }

    #[test]
    fn the_nearest_import_decides_in_any_order() {
        let (a, b) = (iface(1), iface(2));
        let found = |f: &Foreign<'_>| match f.exposed(Ns::Values, V) {
            Lookup::Found(g) => Some(g.module.0),
            _ => None,
        };
        // Each time `b` is nearer: written in a list, or written at all.
        for flip in [false, true] {
            for (a_written, b_open) in [(true, false), (false, false), (false, true)] {
                let mut f = Foreign::new();
                let list = [Exposed::Operator(OP), Exposed::Lower(V)];
                let list = if b_open { &[][..] } else { &list };
                if flip {
                    f.import(b.module, &b, Some(V), b_open, true, list);
                    f.import(a.module, &a, Some(V), true, a_written, &[]);
                } else {
                    f.import(a.module, &a, Some(V), true, a_written, &[]);
                    f.import(b.module, &b, Some(V), b_open, true, list);
                }
                f.finish();
                assert_eq!((op_home(&f), found(&f)), (Some(Some(2)), Some(2)));
                // Behind one prefix a written import hides what every module gets, and no other.
                let one = matches!(f.qualified(Ns::Values, V, V), Lookup::Found(g) if g.module == b.module);
                assert_eq!(one, !a_written);
            }
        }
    }

    #[test]
    fn one_home_through_two_imports_is_not_ambiguous() {
        let a = iface(1);
        let mut f = Foreign::new();
        f.import(a.module, &a, None, true, true, &[]);
        f.import(a.module, &a, Some(V), false, true, &[Exposed::Operator(OP)]);
        f.finish();
        assert_eq!(op_home(&f), Some(Some(1)));
        assert!(matches!(f.exposed(Ns::Values, V), Lookup::Found(_)));
        assert!(matches!(f.qualified(Ns::Values, V, V), Lookup::Found(_)));
        assert!(matches!(f.exposed(Ns::Types, Symbol::LIST), Lookup::Found(GlobalRef::LIST)));
    }
}
