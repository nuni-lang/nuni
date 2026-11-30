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
    /// The quantifier pool every scheme and `local_quant` range points into.
    pub quants: Vec<TypeId>,
    /// The type of every local binder (lambda and `let` definitions, pattern variables).
    pub local_type: IndexVec<LocalId, TypeId>,
    /// The quantifiers of a generalized local (a `let` definition, or a local a destructuring
    /// `let` binds), a range of `quants`; empty when the binder is monomorphic.
    pub local_quant: IndexVec<LocalId, Range>,
    /// `(ExprId, start, len)` into `inst_args`, sorted by `ExprId`: the instantiation of every
    /// use of a generalized definition, in the order of its scheme's quantifiers.
    pub inst: Vec<(ExprId, u32, u32)>,
    /// Instantiation arguments.
    pub inst_args: Vec<TypeId>,
}

impl TypedIr {
    /// The quantifiers of `s`, a scheme of this typed IR.
    pub fn quantifiers(&self, s: Scheme) -> &[TypeId] {
        quantifiers_in(&self.quants, s)
    }
}
