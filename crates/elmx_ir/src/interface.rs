//! A module's interface: what its importers see (values, unions, constructors, aliases and
//! operators, with their types in the interface's own table), and an import as analysis reads
//! it.
//!
//! The interface's types keep their alias nodes on purpose (in alias bodies and constructor
//! arguments): the self-snapshot and recheck read them, and so will the M7 alias-preserving
//! metric, hover and `docs.json`. An importer's inference expands them
//! (`elmx_types`'s `infer/import.rs`), so they never reach another module's types.

use std::sync::Arc;

use elmx_base::{ModuleId, Symbol};

use crate::*;

/// An exposed (or, for the home module, any) value of an interface.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IValue {
    /// The name.
    pub name: Symbol,
    /// The scheme, in the interface's own type table.
    pub scheme: Scheme,
    /// Whether the module exposes it.
    pub exposed: bool,
}

/// A module's canonical name: its package and dotted module name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ModuleName {
    /// Package author.
    pub author: Symbol,
    /// Package project.
    pub project: Symbol,
    /// The dotted module name.
    pub module: Symbol,
}

/// A union constructor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ICtor {
    /// The constructor's name.
    pub name: Symbol,
    /// Its union, an index into [`Interface::unions`].
    pub union: u32,
    /// Its position among the union's constructors.
    pub tag: u32,
    /// Argument types, in the interface's table (over the union's parameters).
    pub args: Vec<TypeId>,
}

/// How much of a union importers see.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visibility {
    /// `Type(..)`: the type and its constructors.
    Open,
    /// `Type`: the type only.
    Closed,
    /// Not exposed.
    Private,
}

/// A union type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IUnion {
    /// The name.
    pub name: Symbol,
    /// Type parameters, by name.
    pub params: Vec<Symbol>,
    /// Its constructors, indices into [`Interface::ctors`].
    pub ctors: Vec<u32>,
    /// What importers see.
    pub visibility: Visibility,
}

/// A type alias.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IAlias {
    /// The name.
    pub name: Symbol,
    /// Type parameters, by name.
    pub params: Vec<Symbol>,
    /// The body, in the interface's table (over the parameters).
    pub body: TypeId,
    /// For a record alias, its fields in declaration order: the argument order of its
    /// constructor (`Point 1 2`).
    pub record_fields: Option<Vec<Symbol>>,
    /// Whether importers see it.
    pub exposed: bool,
}

/// Operator associativity.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Assoc {
    /// `infix left`.
    Left,
    /// `infix non`.
    Non,
    /// `infix right`.
    Right,
}

/// An operator: its function (a value of the same module), associativity and precedence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IBinop {
    /// The operator, such as `+`.
    pub name: Symbol,
    /// The function it stands for, an index into [`Interface::values`].
    pub func: u32,
    /// Associativity.
    pub assoc: Assoc,
    /// Precedence, 0 to 9.
    pub prec: u8,
}

/// A module's interface: what importers see. Immutable once published.
#[derive(Clone, Debug)]
pub struct Interface {
    /// The module.
    pub module: ModuleId,
    /// Its canonical name.
    pub canonical: ModuleName,
    /// Values in the home module's definition order (indexed by `ItemRef` value indices).
    pub values: Vec<IValue>,
    /// Constructors, by union then tag.
    pub ctors: Vec<ICtor>,
    /// Union types.
    pub unions: Vec<IUnion>,
    /// Aliases.
    pub aliases: Vec<IAlias>,
    /// Operators, sorted by name.
    pub binops: Vec<IBinop>,
    /// Importable names → items, sorted by (name, kind): values, constructors of open unions
    /// and record-alias constructors (`ItemRef(Alias, i)`) in the constructor namespace, exposed
    /// unions and aliases in the type namespace.
    pub by_name: Vec<(Symbol, ItemRef)>,
    /// The types the interface mentions.
    pub types: Arc<TypeTable>,
    /// The quantifier pool its values' schemes point into.
    pub quants: Vec<TypeId>,
}

impl Interface {
    /// The quantifiers of `s`, a scheme of this interface.
    pub fn quantifiers(&self, s: Scheme) -> &[TypeId] {
        quantifiers_in(&self.quants, s)
    }
}

/// One import of a module, in the driver's order: the default imports, then the written ones
/// in source order.
#[derive(Clone, Copy, Debug)]
pub struct Import<'a> {
    /// The imported module.
    pub module: ModuleId,
    /// Its interface; `None` for a kernel module (`Elm.Kernel.X`), which brings no names.
    pub interface: Option<&'a Interface>,
    /// What the importing package calls it, which can differ from its own name; `None` with no
    /// interface.
    pub name: Option<Symbol>,
}
