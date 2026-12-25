//! The typed IR: the HIR with every expression's type, what inference produces and recheck
//! verifies.

use nuni_base::IndexVec;

use crate::*;

/// The HIR with types: what `nuni_types` produces and recheck verifies.
#[derive(Clone, Debug, Default)]
pub struct TypedIr {
    /// The canonical HIR.
    pub hir: Hir,
    /// Every type mentioned below.
    pub types: TypeTable,
    /// The type of each expression.
    pub expr_type: IndexVec<ExprId, TypeId>,
    /// The type of each pattern.
    pub pat_type: IndexVec<PatId, TypeId>,
    /// The scheme of each top-level definition.
    pub def_scheme: IndexVec<DefIndex, Scheme>,
    /// Each of [`Hir::other_values`]' schemes: a port's from its annotation, an effect
    /// manager's `command : MyCmd msg -> Cmd msg` / `subscription : MySub msg -> Sub msg`.
    pub other_scheme: Vec<Scheme>,
    /// The scheme of each of the module's methods (`ItemRef(Method, k)` at `k`): the class's
    /// variable its first quantifier, the class on it its first predicate.
    pub method_scheme: Vec<Scheme>,
    /// The quantifier pool every scheme and `local_quant` range points into.
    pub quants: Vec<TypeId>,
    /// The predicate pool every scheme's context and `local_context` range points into.
    pub preds: Vec<Pred>,
    /// The type of every local binder (lambda and `let` definitions, pattern variables).
    pub local_type: IndexVec<LocalId, TypeId>,
    /// The quantifiers of a generalized local (a `let` definition, or a local a destructuring
    /// `let` binds), a range of `quants`; empty when the binder is monomorphic.
    pub local_quant: IndexVec<LocalId, Range<TypeId>>,
    /// The context of a generalized local, over its `local_quant`.
    pub local_context: IndexVec<LocalId, Range<Pred>>,
    /// A range of `inst_args` per use of a generalized definition, sorted by `ExprId`: its
    /// instantiation, in the order of its scheme's quantifiers.
    pub inst: Vec<(ExprId, Range<TypeId>)>,
    /// Instantiation arguments.
    pub inst_args: Vec<TypeId>,
    /// The instances the module's custom types derive, each with its inferred context.
    pub derived: Vec<Derived>,
}

/// An instance a custom type derives (`deriving (Eq)`), with its inferred context.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Derived {
    /// The union, an index into [`Hir::unions`].
    pub union: u32,
    /// The class.
    pub class: GlobalRef,
    /// Its context: each a class on one of the union's parameters, by position.
    pub context: Vec<(GlobalRef, u32)>,
}

impl TypedIr {
    /// The quantifiers of `s`, a scheme of this typed IR.
    pub fn quantifiers(&self, s: Scheme) -> &[TypeId] {
        quantifiers_in(&self.quants, s)
    }

    /// The context of `s`, a scheme of this typed IR.
    pub fn context(&self, s: Scheme) -> &[Pred] {
        s.context.of(&self.preds)
    }
}
