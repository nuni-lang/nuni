//! Core: the backend's first IR, a typed lambda calculus with decision trees and join points
//! (`language.md`, *Elaboration into Core*; join points as in Maurer, Downen, Ariola and
//! Peyton Jones, "Compiling without Continuations", PLDI 2017).
//!
//! A program is its [`Types`], its [`Union`]s and its top-level [`Def`]s. Each definition owns
//! a [`Body`]: flat arrays of expressions with their types and spans, children as ranges of
//! the body's `extra` array, as the frontend's HIR. Polymorphism is ML's: a definition or a
//! `let`-bound variable has quantifiers, and each use names its instantiation, so no type
//! holds a quantifier. Spines (list literals, `if` chains, `let` sequences, operator chains)
//! nest arbitrarily deep, so every walk over a body is iterative ([`Body::walk`]).
//!
//! Lowered Core keeps the program's classes as data ([`crate::class`]): a method's use is an
//! [`Expr::Method`] at an instantiation, resolved to an instance's definition only once that
//! instantiation is closed. Monomorphic Core has no method uses.

use elmx_base::Texts;
use elmx_base::hash::FxHashMap as HashMap;
use elmx_base::{ByteRange, FileId, IndexVec, ModuleId, Packed, Range, Symbol, newtype_index};
use elmx_ir::{DefIndex, ModuleName};

use crate::class::{Class, ClassId, Head, Instance, Method, MethodId};
use crate::prim::Prim;
use crate::types::{Type, TypeId, Types, Union, UnionId};

newtype_index!(
    /// A top-level definition of the program.
    pub struct DefId;
);
newtype_index!(
    /// An expression of a [`Body`].
    pub struct ExprId;
);
newtype_index!(
    /// A variable of a [`Body`]: bound exactly once.
    pub struct VarId;
);
newtype_index!(
    /// A primitive (`Basics.add`), interned once per program in [`Core::primitives`]:
    /// monomorphization resolves it at its type to a [`Prim`] of [`crate::PRIMS`] or a
    /// generated function, the interpreter at its values.
    pub struct PrimitiveRef;
);
newtype_index!(
    /// A string literal's bytes in [`Core::strings`].
    pub struct StrId;
);

macro_rules! packed {
    ($($id:ident),*) => {$(
        impl Packed for $id {
            fn unpack(raw: u32) -> Self {
                $id(raw)
            }
        }
    )*};
}
packed!(ExprId, VarId, TypeId);

/// A whole program in Core.
#[derive(Clone, Debug, Default)]
pub struct Core {
    /// Every type.
    pub types: Types,
    /// Every union, the built-in ones first ([`UnionId::LIST`]…).
    pub unions: IndexVec<UnionId, Union>,
    /// Every top-level definition.
    pub defs: IndexVec<DefId, Def>,
    /// Primitives by name, `<module>.<name>` (`Basics.add`).
    pub primitives: IndexVec<PrimitiveRef, String>,
    /// String literals, decoded (UTF-8).
    pub strings: Texts<StrId>,
    /// What the backend knows of the core library.
    pub known: Known,
    /// Every record field's name, ranked by its text: the order a record's fields are compared
    /// and laid out in, never the symbols' (I12).
    pub field_ranks: HashMap<Symbol, u32>,
    /// Names retained for Debug, indexed by union and tag or by field symbol.
    pub ctor_names: HashMap<UnionId, Vec<String>>,
    /// Record labels, including those introduced by aliases.
    pub field_names: HashMap<Symbol, String>,
    /// Per module given to lowering, its first definition's ID ([`Core::def`]); empty after
    /// monomorphization.
    pub(crate) first_def: Vec<Option<DefId>>,
    /// Every method of the program (lowered Core only).
    pub methods: IndexVec<MethodId, Method>,
    /// Every class of the program (lowered Core only).
    pub classes: IndexVec<ClassId, Class>,
    /// Every instance of the program, by class and head (lowered Core only).
    pub instances: HashMap<(ClassId, Head), Instance>,
    /// Those the compiler writes for records ([`crate::codec`]), by class and field names, in
    /// the order of a record's type (lowered Core only).
    pub record_instances: HashMap<(ClassId, Box<[Symbol]>), Instance>,
}

/// The parts of the core library the backend builds on, if the program has them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    /// `Bool`: `True` is tag 0, `False` tag 1.
    pub bool: Option<UnionId>,
    /// `Order`: `LT`, `EQ` and `GT` are tags 0, 1 and 2.
    pub order: Option<UnionId>,
    /// `Maybe`: `Just` is tag 0, `Nothing` tag 1.
    pub maybe: Option<UnionId>,
    /// The core library's ordered dictionary.
    pub dict: Option<UnionId>,
    /// The core library's set, backed by a dictionary.
    pub set: Option<UnionId>,
    /// `List.append`, what `++` on lists is (lowered Core only).
    pub list_append: Option<DefId>,
    /// The class of `==`: `Basics.Eq`.
    pub eq: Option<ClassId>,
    /// The class of `compare`: `Basics.Ord`.
    pub ord: Option<ClassId>,
    /// `Num`'s method a whole literal is a use of, at a type that is not a machine number.
    pub from_int: Option<MethodId>,
    /// `Num`'s method `-x` is.
    pub negate: Option<MethodId>,
    /// The rank of elm/core's List.sortBy, shared by its monomorphic instances.
    pub list_sort_by_rank: Option<u32>,
}

impl Core {
    /// A program of the built-in unions alone: `List` and `()`. Lowering adds the tuple of
    /// each arity the program uses ([`Union::tuple`]).
    pub(crate) fn with_builtins() -> Core {
        let mut core = Core::default();
        let a = core.types.var();
        let list_a = core.types.intern(Type::Union(UnionId::LIST, [a].into()));
        let list = Union {
            name: Some(Symbol::LIST),
            params: vec![a],
            ctors: vec![vec![], vec![a, list_a]],
        };
        core.unions.push(list);
        core.unions.push(Union::tuple(Vec::new()));
        core
    }

    /// A program with no definitions over this one's types, unions, strings and known parts:
    /// what a pass that rebuilds the definitions starts from.
    pub fn without_defs(&self) -> Core {
        Core {
            types: self.types.clone(),
            unions: self.unions.clone(),
            strings: self.strings.clone(),
            known: self.known,
            field_ranks: self.field_ranks.clone(),
            ctor_names: self.ctor_names.clone(),
            field_names: self.field_names.clone(),
            ..Core::default()
        }
    }

    /// The positions of `names`, a record type's fields, in the order of their text.
    pub fn by_name(&self, names: &[Symbol]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_by_key(|&k| self.field_ranks[&names[k]]);
        order
    }

    /// The Core definition of definition `index` of `module`, if lowering was given it.
    pub fn def(&self, module: ModuleId, index: DefIndex) -> Option<DefId> {
        let first = (*self.first_def.get(module.0 as usize)?)?;
        Some(DefId(first.0 + index.0))
    }
}

/// Where code comes from: a source definition's name and place. A generated definition takes
/// the site of the code that needed it; a local function, its own name at its own place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Site {
    /// The definition's name, or a local function's.
    pub name: Symbol,
    /// Its module.
    pub home: ModuleName,
    /// Its module's file.
    pub file: FileId,
    /// Where its name is.
    pub span: ByteRange,
}

/// A top-level definition.
#[derive(Clone, Debug)]
pub struct Def {
    /// Its name and place.
    pub site: Site,
    /// Its position in the order of globals (by name, then module, then package), which
    /// orders the evaluation of top-level values ([`crate::reach`]).
    pub rank: u32,
    /// Its quantified variables.
    pub quant: Vec<TypeId>,
    /// Whether its scheme has a context: its value depends on the types its quantifiers stand
    /// for, which resolve the methods it uses (lowered Core only).
    pub constrained: bool,
    /// Its type.
    pub ty: TypeId,
    /// Its value.
    pub body: Body,
}

/// An expression. Children are ranges of the body's `extra` array, or IDs of expressions,
/// variables or join points of the same body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Expr {
    /// An `Int` literal.
    Int(i64),
    /// A `Float` literal: its bits.
    Float(u64),
    /// A `Char` literal: its code point.
    Char(u32),
    /// A `String` literal.
    Str(StrId),
    /// A variable at the instantiation of its binder's quantifiers (none if it has none, or
    /// if it is used at its own type, as in a recursive use).
    Local(VarId, Range<TypeId>),
    /// A top-level definition at an instantiation, as [`Expr::Local`].
    Global(DefId, Range<TypeId>),
    /// A method at an instantiation of its quantifiers, its class's variable first: the
    /// definition [`Core::resolve`] finds for it (lowered Core only).
    Method(MethodId, Range<TypeId>),
    /// A primitive, of whatever type its use gives it (lowered Core only).
    Primitive(PrimitiveRef),
    /// An operation, what monomorphization resolves a primitive at a type to.
    Prim(Prim),
    /// Constructor `tag` of the node's union type, applied to all its fields.
    Con {
        /// The constructor.
        tag: u32,
        /// One argument per field.
        args: Range<ExprId>,
    },
    /// Field `index` of a variable known to hold constructor `tag` of its union type.
    Field {
        /// The variable.
        of: VarId,
        /// Its constructor.
        tag: u32,
        /// The field.
        index: u32,
    },
    /// A record of the node's type, which is closed: one argument per field, in the type's
    /// order.
    Record {
        /// The fields' values.
        args: Range<ExprId>,
    },
    /// Field `field` of a variable holding a record.
    Access {
        /// The variable.
        of: VarId,
        /// The field.
        field: Symbol,
    },
    /// A copy of a variable's record with some fields replaced, each named (so the record's
    /// type may be open).
    Update {
        /// The variable.
        of: VarId,
        /// Each replaced field and its new value, in [`Body::pairs`].
        fields: Range<(Symbol, ExprId)>,
    },
    /// `f a…`, curried: the function, then the arguments.
    App {
        /// The function.
        func: ExprId,
        /// The arguments.
        args: Range<ExprId>,
    },
    /// `\x… -> body`.
    Lam {
        /// The parameters.
        params: Range<VarId>,
        /// The body.
        body: ExprId,
    },
    /// `let var = value in body`.
    Let {
        /// The bound variable.
        var: VarId,
        /// Its value.
        value: ExprId,
        /// The body.
        body: ExprId,
    },
    /// Mutually recursive functions: each variable is bound to its lambda in all of them and
    /// in the body.
    LetRec {
        /// The bound variables, each followed by its value.
        binds: Range<(VarId, ExprId)>,
        /// The body.
        body: ExprId,
    },
    /// A decision: the first arm whose test the variable passes.
    Switch {
        /// The tested variable.
        on: VarId,
        /// The arms, in [`Body::arms`]; a [`Test::Default`] arm is last.
        arms: Range<Arm>,
    },
    /// `join j(params) = rhs in body`: `rhs` runs when `body` jumps to this node.
    Join {
        /// The parameters.
        params: Range<VarId>,
        /// The join point's code.
        rhs: ExprId,
        /// The code that may jump to it, in tail position.
        body: ExprId,
    },
    /// A jump to an enclosing [`Expr::Join`] with its arguments.
    Jump {
        /// The join point.
        to: ExprId,
        /// One argument per parameter.
        args: Range<ExprId>,
    },
    /// A decision no arm takes: the incomplete-match trap.
    Fail,
    /// What the backend cannot run yet: a reachable one is a `Backend` diagnostic.
    Unsupported(Reason),
}

const _: () = assert!(size_of::<Expr>() <= 24);

/// Why an expression is [`Expr::Unsupported`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reason {
    /// A trusted dependency's erroneous code (`ExprKind::Error`, a poisoned type, or a
    /// malformed number).
    Error,
    /// A recursive value: a definition with no parameters in a recursive group.
    RecursiveValue,
    /// A definition whose module was not given to lowering.
    Missing,
    /// A port, or an effect manager's function: there is no Elm runtime to run it.
    Effect,
}

/// A [`Expr::Switch`] arm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Arm {
    /// What the scrutinee must be.
    pub test: Test,
    /// What runs then.
    pub body: ExprId,
}

/// An arm's test.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Test {
    /// Constructor `tag` of the scrutinee's union.
    Tag(u32),
    /// An `Int`.
    Int(i64),
    /// A `Char`: its code point.
    Char(u32),
    /// A `String`.
    Str(StrId),
    /// Anything the earlier arms do not take.
    Default,
}

/// A variable's binding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Binder {
    /// Its source name.
    pub name: Symbol,
    /// Its type.
    pub ty: TypeId,
    /// Its quantified variables, in the body's `extra`.
    pub quant: Range<TypeId>,
    /// Whether its scheme has a context, as [`Def::constrained`], or it is a member of a
    /// recursive group with one that has: a group is copied per instantiation as a whole.
    pub constrained: bool,
}

/// A definition's code: flat arrays indexed by [`ExprId`] and [`VarId`].
#[derive(Clone, Debug, Default)]
pub struct Body {
    /// The value's expression.
    pub root: ExprId,
    /// Expressions.
    pub exprs: IndexVec<ExprId, Expr>,
    /// The type of each expression.
    pub types: IndexVec<ExprId, TypeId>,
    /// The source range of each expression, in its definition's file.
    pub spans: IndexVec<ExprId, ByteRange>,
    /// Variables.
    pub vars: IndexVec<VarId, Binder>,
    /// Switch arms.
    pub arms: Vec<Arm>,
    extra: Vec<u32>,
}

impl Body {
    /// Adds an expression.
    pub fn push(&mut self, expr: Expr, ty: TypeId, span: ByteRange) -> ExprId {
        self.types.extend_one(ty);
        self.spans.extend_one(span);
        self.exprs.push(expr)
    }

    /// Adds a variable.
    pub fn var(&mut self, name: Symbol, ty: TypeId, quant: &[TypeId]) -> VarId {
        let quant = self.list(quant.iter().map(|t| t.0));
        self.vars.push(Binder { name, ty, quant, constrained: false })
    }

    /// Stores `items` in `extra`, returning their range.
    pub fn list<T>(&mut self, items: impl IntoIterator<Item = u32>) -> Range<T> {
        let start = self.extra.len() as u32;
        self.extra.extend(items);
        Range::new(start, self.extra.len() as u32 - start)
    }

    /// Stores switch arms, returning their range.
    pub fn arm_list(&mut self, arms: impl IntoIterator<Item = Arm>) -> Range<Arm> {
        Range::push(&mut self.arms, arms)
    }

    /// The elements of a range of `extra`.
    pub fn ids<T: Packed>(
        &self,
        r: Range<T>,
    ) -> impl DoubleEndedIterator<Item = T> + ExactSizeIterator + '_ {
        self.extra[r.as_usize()].iter().map(|&x| T::unpack(x))
    }

    /// The instantiation of a use at `inst` of a binder quantified over `quant`: a use with
    /// none is at the binder's own type.
    pub fn instantiation(&self, quant: &[TypeId], inst: Range<TypeId>) -> Vec<TypeId> {
        if inst.len == 0 { quant.to_vec() } else { self.ids(inst).collect() }
    }

    /// Element `i` of a range of `extra`.
    pub fn at<T: Packed>(&self, r: Range<T>, i: usize) -> T {
        T::unpack(self.extra[r.start as usize + i])
    }

    /// The pairs of a range of `extra`: a [`Expr::LetRec`]'s bindings, an [`Expr::Update`]'s
    /// fields.
    pub fn pairs<A: Packed, B: Packed>(
        &self,
        r: Range<(A, B)>,
    ) -> impl DoubleEndedIterator<Item = (A, B)> + ExactSizeIterator + '_ {
        self.extra[r.as_usize()]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| (A::unpack(a), B::unpack(b)))
    }

    /// The arms of a [`Expr::Switch`].
    pub fn arms(&self, r: Range<Arm>) -> &[Arm] {
        &self.arms[r.as_usize()]
    }

    /// Every expression reachable from the root, each before its children, the children in
    /// evaluation order (preorder, from an explicit stack).
    pub fn walk(&self) -> impl Iterator<Item = ExprId> + '_ {
        self.walk_from(self.root)
    }

    /// [`Body::walk`] from `e`.
    pub fn walk_from(&self, e: ExprId) -> impl Iterator<Item = ExprId> + '_ {
        let mut stack = vec![e];
        std::iter::from_fn(move || {
            let e = stack.pop()?;
            self.push_children(e, &mut stack);
            Some(e)
        })
    }

    /// The variables `e`'s subtree uses but does not bind, in order (a body binds each
    /// variable once, so one bound anywhere in the subtree is bound in it).
    pub fn free_vars(&self, e: ExprId) -> Vec<VarId> {
        let mut bound = vec![false; self.vars.len()];
        let mut used = Vec::new();
        for x in self.walk_from(e) {
            match self.exprs[x] {
                Expr::Lam { params, .. } | Expr::Join { params, .. } => {
                    self.ids(params).for_each(|p| bound[p.0 as usize] = true);
                }
                Expr::Let { var, .. } => bound[var.0 as usize] = true,
                Expr::LetRec { binds, .. } => {
                    self.pairs(binds).for_each(|(v, _)| bound[v.0 as usize] = true);
                }
                Expr::Local(v, _)
                | Expr::Field { of: v, .. }
                | Expr::Access { of: v, .. }
                | Expr::Update { of: v, .. }
                | Expr::Switch { on: v, .. } => {
                    used.push(v);
                }
                _ => {}
            }
        }
        used.sort_unstable();
        used.dedup();
        used.retain(|v| !bound[v.0 as usize]);
        used
    }

    /// Pushes `e`'s children onto `stack` last first, so they pop in evaluation order (a
    /// jump's target and a variable are not children).
    pub fn push_children(&self, e: ExprId, stack: &mut Vec<ExprId>) {
        match self.exprs[e] {
            Expr::Int(_)
            | Expr::Float(_)
            | Expr::Char(_)
            | Expr::Str(_)
            | Expr::Local(..)
            | Expr::Global(..)
            | Expr::Method(..)
            | Expr::Primitive(_)
            | Expr::Prim(_)
            | Expr::Field { .. }
            | Expr::Access { .. }
            | Expr::Fail
            | Expr::Unsupported(_) => {}
            Expr::Con { args, .. } | Expr::Record { args } | Expr::Jump { args, .. } => {
                stack.extend(self.ids(args).rev());
            }
            Expr::Update { fields, .. } => stack.extend(self.pairs(fields).rev().map(|(_, x)| x)),
            Expr::App { func, args } => {
                stack.extend(self.ids(args).rev());
                stack.push(func);
            }
            Expr::Lam { body, .. } => stack.push(body),
            Expr::Let { value, body, .. } => stack.extend([body, value]),
            Expr::LetRec { binds, body } => {
                stack.push(body);
                stack.extend(self.pairs(binds).rev().map(|(_, value)| value));
            }
            Expr::Switch { arms, .. } => stack.extend(self.arms(arms).iter().rev().map(|a| a.body)),
            Expr::Join { rhs, body, .. } => stack.extend([rhs, body]),
        }
    }
}
