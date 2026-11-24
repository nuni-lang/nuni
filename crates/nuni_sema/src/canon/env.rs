//! The imported names in scope (`Canonicalize/Environment/Foreign.hs`): per namespace, the
//! unqualified names that imports expose and the qualified ones, each to every item it may
//! mean. A name meaning two different items is ambiguous only where it is used
//! (`Environment.hs` `findType` and friends). The module's own declarations are looked up
//! first by the canonicalizer: they override imported names, as Elm's `Map.union` and
//! `Map.insert` in `Environment/Local.hs` do.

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

fn lookup(found: Option<&Vec<GlobalRef>>) -> Lookup {
    match found.map(Vec::as_slice) {
        Some([one]) => Lookup::Found(*one),
        Some([]) | None => Lookup::Missing,
        Some(many) => Lookup::Ambiguous(many.to_vec()),
    }
}

/// One namespace: values, types or constructors.
#[derive(Default)]
pub(crate) struct Namespace {
    exposed: HashMap<Symbol, Vec<GlobalRef>>,
    qualified: HashMap<(Symbol, Symbol), Vec<GlobalRef>>,
}

impl Namespace {
    /// Adds a meaning to an unqualified name (`addExposed`, a union of homes).
    pub(crate) fn add(&mut self, name: Symbol, g: GlobalRef) {
        let v = self.exposed.entry(name).or_default();
        if !v.contains(&g) {
            v.push(g);
        }
    }

    /// Replaces every meaning of an unqualified name: an explicitly exposed type or operator
    /// (`Foreign.hs` `Map.insert`), so `import B exposing (T)` hides an earlier import's `T`.
    pub(crate) fn set(&mut self, name: Symbol, g: GlobalRef) {
        self.exposed.insert(name, vec![g]);
    }

    fn add_qualified(&mut self, prefix: Symbol, name: Symbol, g: GlobalRef) {
        let v = self.qualified.entry((prefix, name)).or_default();
        if !v.contains(&g) {
            v.push(g);
        }
    }

    /// An unqualified name.
    pub(crate) fn exposed(&self, name: Symbol) -> Lookup {
        lookup(self.exposed.get(&name))
    }

    /// `Prefix.name`.
    pub(crate) fn qualified(&self, prefix: Symbol, name: Symbol) -> Lookup {
        lookup(self.qualified.get(&(prefix, name)))
    }
}

/// What a module's imports bring into scope.
pub(crate) struct Foreign<'a> {
    pub values: Namespace,
    pub types: Namespace,
    pub ctors: Namespace,
    /// Operators: each to every imported operator it may mean.
    pub binops: HashMap<Symbol, Vec<Binop>>,
    /// The imported interfaces.
    pub interfaces: HashMap<ModuleId, &'a Interface>,
}

/// An imported operator, resolved when imported so a use needs one lookup.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Binop {
    /// The module that declares it.
    pub module: ModuleId,
    /// Its function.
    pub func: GlobalRef,
    pub assoc: Assoc,
    pub prec: u8,
}

/// The operator `iface.binops[i]` of `module`.
fn binop(module: ModuleId, iface: &Interface, i: usize) -> Binop {
    let b = &iface.binops[i];
    let func = GlobalRef { module, item: ItemRef::new(ItemKind::Value, b.func) };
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
}

impl<'a> Foreign<'a> {
    /// The scope before any import: only the built-in `List` type (`Foreign.hs:62-64`).
    pub(crate) fn new() -> Self {
        let mut f = Foreign {
            values: Namespace::default(),
            types: Namespace::default(),
            ctors: Namespace::default(),
            binops: HashMap::default(),
            interfaces: HashMap::default(),
        };
        f.types.add(Symbol::LIST, GlobalRef::LIST);
        f
    }

    /// Adds one import of `module` (`addImport`): every importable name under `prefix`, and
    /// unqualified either all of them (`open`) or the `exposing` entries, each of which may
    /// be wrong.
    pub(crate) fn import(
        &mut self,
        module: ModuleId,
        iface: &'a Interface,
        prefix: Option<Symbol>,
        open: bool,
        exposing: &[Exposed],
    ) -> Vec<(usize, ImportProblem)> {
        self.interfaces.insert(module, iface);
        let g = |item| GlobalRef { module, item };
        for &(name, item) in &iface.by_name {
            let ns = match item.kind() {
                ItemKind::Value => &mut self.values,
                ItemKind::Ctor => &mut self.ctors,
                ItemKind::Union => &mut self.types,
                ItemKind::Alias => {
                    // The type, and for a record alias its constructor.
                    let alias = &iface.aliases[item.index() as usize];
                    if alias.record_fields.is_some() {
                        if let Some(p) = prefix {
                            self.ctors.add_qualified(p, name, g(item));
                        }
                        if open {
                            self.ctors.add(name, g(item));
                        }
                    }
                    &mut self.types
                }
            };
            if let Some(p) = prefix {
                ns.add_qualified(p, name, g(item));
            }
            if open {
                ns.add(name, g(item));
            }
        }
        if open {
            for (i, b) in iface.binops.iter().enumerate() {
                let op = binop(module, iface, i);
                let v = self.binops.entry(b.name).or_default();
                if !v.contains(&op) {
                    v.push(op);
                }
            }
        }
        let mut problems = Vec::new();
        for (k, e) in exposing.iter().enumerate() {
            if let Err(p) = self.expose(module, iface, e) {
                problems.push((k, p));
            }
        }
        problems
    }

    fn expose(
        &mut self,
        module: ModuleId,
        iface: &Interface,
        e: &Exposed,
    ) -> Result<(), ImportProblem> {
        let g = |item| GlobalRef { module, item };
        let find = |name: Symbol, kinds: &[ItemKind]| {
            let at = iface.by_name.partition_point(|(s, _)| *s < name);
            iface.by_name[at..]
                .iter()
                .take_while(|(s, _)| *s == name)
                .map(|&(_, r)| r)
                .find(|r| kinds.contains(&r.kind()))
        };
        match *e {
            Exposed::Lower(name) => match find(name, &[ItemKind::Value]) {
                Some(item) => {
                    self.values.add(name, g(item));
                    Ok(())
                }
                None => Err(ImportProblem::NotFound),
            },
            Exposed::Upper { name, open } => {
                match find(name, &[ItemKind::Union, ItemKind::Alias]) {
                    Some(item) if item.kind() == ItemKind::Union => {
                        self.types.set(name, g(item));
                        if open {
                            // A closed union's constructors are not importable: `T(..)` of
                            // one brings none (`I.toPublicUnion`).
                            let u = &iface.unions[item.index() as usize];
                            if u.visibility == Visibility::Open {
                                for &c in &u.ctors {
                                    let ctor = &iface.ctors[c as usize];
                                    self.ctors.add(ctor.name, g(ItemRef::new(ItemKind::Ctor, c)));
                                }
                            }
                        }
                        Ok(())
                    }
                    Some(_) if open => Err(ImportProblem::OpenAlias),
                    Some(item) => {
                        self.types.set(name, g(item));
                        if iface.aliases[item.index() as usize].record_fields.is_some() {
                            self.ctors.add(name, g(item));
                        }
                        Ok(())
                    }
                    None => match find(name, &[ItemKind::Ctor]) {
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
                    self.binops.insert(op, vec![binop(module, iface, i)]);
                    Ok(())
                }
                None => Err(ImportProblem::NotFound),
            },
        }
    }
}
