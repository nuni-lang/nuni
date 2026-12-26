//! A module's interface: what its importers see (values, unions, constructors, aliases,
//! operators, classes and their methods, with their types in the interface's own table), every
//! instance it holds, and an import as analysis reads it.
//!
//! The interface's types keep their alias nodes on purpose (in alias bodies and constructor
//! arguments): the self-snapshot and recheck read them, and so will the M7 alias-preserving
//! metric, hover and `docs.json`. An importer's inference expands them
//! (`nuni_types`'s `infer/import.rs`), so they never reach another module's types.

use std::sync::Arc;

use nuni_base::{ModuleId, Symbol};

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

impl ModuleName {
    /// Whether it is the core library's module `name`.
    pub fn is_core(self, name: Symbol) -> bool {
        (self.author, self.project, self.module) == (Symbol::NUNI, Symbol::CORE, name)
    }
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
    /// Their kinds.
    pub kinds: Vec<Kind>,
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
    /// Their kinds.
    pub kinds: Vec<Kind>,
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

/// An operator: its function (a value or a method of the same module), associativity and
/// precedence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IBinop {
    /// The operator, such as `+`.
    pub name: Symbol,
    /// The function it stands for: `ItemRef(Value, _)` or `ItemRef(Method, _)` of the module
    /// (`==` is `Eq`'s `eq`).
    pub func: ItemRef,
    /// Associativity.
    pub assoc: Assoc,
    /// Precedence, 0 to 9.
    pub prec: u8,
}

/// A class.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IClass {
    /// The name.
    pub name: Symbol,
    /// Its type variable.
    pub var: Symbol,
    /// The kind of its variable: `*` for a class over types, `* -> *` for one over type
    /// constructors such as `List`.
    pub kind: Kind,
    /// Its superclasses.
    pub supers: Vec<GlobalRef>,
    /// Its methods, indices into [`Interface::methods`], in order.
    pub methods: Vec<u32>,
    /// What importers see: `Class(..)` the class and its methods, `Class` the name alone.
    pub visibility: Visibility,
}

/// A method of a class: a value of the class's module.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IMethod {
    /// The name.
    pub name: Symbol,
    /// Its class, an index into [`Interface::classes`].
    pub class: u32,
    /// Its annotation's scheme, in the interface's own table: the class's variable is the
    /// first quantifier, then the others in order of appearance; the class on its variable is
    /// the first predicate, then the method's own constraints.
    pub scheme: Scheme,
    /// Its default definition, an index into [`Interface::values`], if it has one.
    pub default: Option<u32>,
}

/// An instance. Instances are global: an importer never names one, and it is found through
/// the interface of its class's module or of its head type's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IInstance {
    /// The class.
    pub class: GlobalRef,
    /// The head's type constructor.
    pub head: TyCon,
    /// How many variables the head applies it to (fewer than its parameters for a partial
    /// application such as `Functor (Result e)`).
    pub arity: u32,
    /// Its context: each a class on one of the head's variables, by position.
    pub context: Vec<(GlobalRef, u32)>,
    /// Each method it defines (`ItemRef(Method, _)` of the class) with its definition, an
    /// index into [`Interface::values`]; a method it leaves out takes the class's default.
    /// None for a derived instance.
    pub methods: Vec<(GlobalRef, u32)>,
    /// Whether the type derives it: its methods are written by the compiler, as a record's
    /// are ([`CoreClass`]).
    pub derived: bool,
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
    /// Classes, exposed or not.
    pub classes: Vec<IClass>,
    /// Methods, by class then position (indexed by `ItemRef` method indices).
    pub methods: Vec<IMethod>,
    /// Every instance the module declares.
    pub instances: Vec<IInstance>,
    /// Importable names → items, sorted by (name, kind): values and the methods of open
    /// classes in the value namespace, constructors of open unions and record-alias
    /// constructors (`ItemRef(Alias, i)`) in the constructor namespace, exposed unions and
    /// aliases in the type namespace, exposed classes in the class namespace.
    pub by_name: Vec<(Symbol, ItemRef)>,
    /// The types the interface mentions.
    pub types: Arc<TypeTable>,
    /// The quantifier pool its values' schemes point into.
    pub quants: Vec<TypeId>,
    /// The predicate pool its values' contexts point into.
    pub preds: Vec<Pred>,
}

impl Interface {
    /// An interface with nothing in it, for a module that was not analyzed.
    pub fn empty(module: ModuleId, canonical: ModuleName) -> Self {
        Interface {
            module,
            canonical,
            values: Vec::new(),
            ctors: Vec::new(),
            unions: Vec::new(),
            aliases: Vec::new(),
            binops: Vec::new(),
            classes: Vec::new(),
            methods: Vec::new(),
            instances: Vec::new(),
            by_name: Vec::new(),
            types: Arc::new(TypeTable::default()),
            quants: Vec::new(),
            preds: Vec::new(),
        }
    }

    /// The kinds of type `item`'s parameters (a union or an alias).
    pub fn param_kinds(&self, item: ItemRef) -> &[Kind] {
        let i = item.index() as usize;
        match item.kind() {
            ItemKind::Union => &self.unions[i].kinds,
            ItemKind::Alias => &self.aliases[i].kinds,
            ItemKind::Value | ItemKind::Ctor | ItemKind::Class | ItemKind::Method => {
                unreachable!("not a type")
            }
        }
    }

    /// The quantifiers of `s`, a scheme of this interface.
    pub fn quantifiers(&self, s: Scheme) -> &[TypeId] {
        quantifiers_in(&self.quants, s)
    }

    /// The context of `s`, a scheme of this interface.
    pub fn context(&self, s: Scheme) -> &[Pred] {
        s.context.of(&self.preds)
    }
}

/// One import of a module, in the driver's order: the default imports, then the written ones
/// in source order.
#[derive(Clone, Copy, Debug)]
pub struct Import<'a> {
    /// The imported module.
    pub module: ModuleId,
    /// Its interface; `None` for a kernel module (`Nuni.Kernel.X`), which brings no names.
    pub interface: Option<&'a Interface>,
    /// What the importing package calls it, which can differ from its own name; `None` with no
    /// interface.
    pub name: Option<Symbol>,
}
