//! Inference's vocabulary: type variables, levels and ranges into the child pools.
//!
//! Each is a newtype with a private field, so only the impls here reach the `u32` underneath:
//! a variable cannot be mistaken for a level, a depth or a constructor id, and a range of the
//! variable pool cannot index the field pool. All are `u32`-sized (a range is two), so the
//! per-variable arrays stay flat (struct of arrays) and `Content` stays within 16 bytes.
//!
//! `Var`'s `Idx` and `Key` impls exist for `IndexVec` and the scratch sets (`crate::marks`)
//! only: code outside this module never calls `from_usize`, `index` or `slot` itself.

use std::marker::PhantomData;
use std::ops;

use nuni_base::Idx;

use crate::marks::Key;

/// A type variable: an index into the per-variable arrays (`parent`, `level`, `content`, …).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub(super) struct Var(u32);

impl Var {
    /// "No variable" in flat per-variable arrays (a local before its binder is inferred).
    pub(super) const NONE: Var = Var(u32::MAX);
    /// Variable 0, the placeholder (`Error`) unvisited entries point at.
    pub(super) const PLACEHOLDER: Var = Var(0);

    /// The variable's number, as a frozen type's identity (`TypeNode::Var`'s `id`).
    #[inline]
    pub(super) fn as_u32(self) -> u32 {
        self.0
    }
}

impl Idx for Var {
    #[inline]
    fn from_usize(i: usize) -> Self {
        Var(u32::try_from(i).expect("Var overflowed u32"))
    }
    #[inline]
    fn index(self) -> usize {
        self.0 as usize
    }
}

/// A let-level (Rémy's levels): the depth of `let` nesting a variable was created at, or
/// [`Level::GENERIC`] once generalized. Levels compare with levels, never with variables.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub(super) struct Level(u32);

impl Level {
    /// The module's own level: ground nodes, and what the top-level groups generalize over.
    pub(super) const TOP: Level = Level(0);
    /// A generalized variable's level: above every other.
    pub(super) const GENERIC: Level = Level(u32::MAX);

    /// The level one `let` deeper.
    #[inline]
    pub(super) fn inner(self) -> Level {
        Level(self.0 + 1)
    }

    /// The level enclosing this one ([`Level::TOP`]'s is itself).
    #[inline]
    pub(super) fn outer(self) -> Level {
        Level(self.0.saturating_sub(1))
    }
}

/// A range of a pool of `T`s (`len` counts elements, unlike `nuni_ir::Range`, whose `len`
/// counts `u32`s). [`VarRange`] for the variable pools, [`FieldRange`] for the field pool.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct PoolRange<T> {
    start: u32,
    len: u32,
    of: PhantomData<fn() -> T>,
}

/// A range of `Var`s in `pool` (`App` arguments, `Tuple` members) or `gen_pool`.
pub(super) type VarRange = PoolRange<Var>;
/// A range of `(field, variable)` pairs in `fpool`, sorted by field rank.
pub(super) type FieldRange = PoolRange<(nuni_base::Symbol, Var)>;

impl<T> PoolRange<T> {
    /// The empty range.
    pub(super) const EMPTY: Self = PoolRange { start: 0, len: 0, of: PhantomData };

    /// The range `pool[start..end]`.
    #[inline]
    pub(super) fn between(start: usize, end: usize) -> Self {
        PoolRange { start: start as u32, len: (end - start) as u32, of: PhantomData }
    }

    /// Appends `items` to `pool`; their range there.
    #[inline]
    pub(super) fn append(pool: &mut Vec<T>, items: &[T]) -> Self
    where
        T: Copy,
    {
        let start = pool.len();
        pool.extend_from_slice(items);
        PoolRange { start: start as u32, len: items.len() as u32, of: PhantomData }
    }

    /// The number of elements.
    #[inline]
    pub(super) fn len(&self) -> u32 {
        self.len
    }

    /// The pool index of element `i`.
    #[inline]
    pub(super) fn at(self, i: u32) -> usize {
        (self.start + i) as usize
    }

    /// The pool indices of the range.
    #[inline]
    pub(super) fn indices(self) -> ops::Range<usize> {
        self.start as usize..(self.start + self.len) as usize
    }

    /// Elements `from..from + len` of the range.
    #[inline]
    pub(super) fn sub(self, from: u32, len: u32) -> Self {
        PoolRange { start: self.start + from, len, of: PhantomData }
    }
}

impl Key for Var {
    #[inline]
    fn slot(self) -> usize {
        self.0 as usize
    }
}
