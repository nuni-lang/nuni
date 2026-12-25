//! Typed `u32` indices and the vectors they index.
//!
//! Compiler data lives in flat arrays addressed by small integer IDs rather than pointers
//! (data-oriented design: compact, cache-friendly, trivially serializable). A newtype per
//! ID kind keeps an `ExprId` from indexing a pattern array. [`IndexVec`] is a `Vec` that
//! can only be indexed by its own ID type.

use std::fmt;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

/// A typed index that fits in a `u32`.
pub trait Idx: Copy + Eq + Ord + std::hash::Hash + fmt::Debug {
    /// Builds the index from a position. Panics if `i` does not fit in `u32`.
    fn from_usize(i: usize) -> Self;
    /// The position this index denotes.
    fn index(self) -> usize;
}

/// A bare `u32` index, for a store whose entries no ID type names (a pattern literal's pool
/// entry).
impl Idx for u32 {
    #[inline]
    fn from_usize(i: usize) -> Self {
        u32::try_from(i).expect("index overflowed u32")
    }
    #[inline]
    fn index(self) -> usize {
        self as usize
    }
}

/// Declares a `u32` newtype implementing [`Idx`].
///
/// ```
/// nuni_base::newtype_index!(
///     /// The ID of an example thing.
///     pub struct ThingId;
/// );
/// ```
#[macro_export]
macro_rules! newtype_index {
    ($(#[$meta:meta])* $vis:vis struct $name:ident;) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        #[repr(transparent)]
        $vis struct $name(pub u32);

        impl $crate::index::Idx for $name {
            #[inline]
            fn from_usize(i: usize) -> Self {
                $name(u32::try_from(i).expect(concat!(stringify!($name), " overflowed u32")))
            }
            #[inline]
            fn index(self) -> usize {
                self.0 as usize
            }
        }

        impl ::std::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

/// A vector indexed by a typed ID.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct IndexVec<I: Idx, T> {
    raw: Vec<T>,
    _marker: PhantomData<fn(&I)>,
}

impl<I: Idx, T> IndexVec<I, T> {
    /// An empty vector.
    pub const fn new() -> Self {
        IndexVec { raw: Vec::new(), _marker: PhantomData }
    }

    /// An empty vector with room for `n` elements.
    pub fn with_capacity(n: usize) -> Self {
        IndexVec { raw: Vec::with_capacity(n), _marker: PhantomData }
    }

    /// Appends `value` and returns its index.
    #[inline]
    pub fn push(&mut self, value: T) -> I {
        let id = I::from_usize(self.raw.len());
        self.raw.push(value);
        id
    }

    /// Appends `value` without issuing its index: for an array kept parallel to one that
    /// issues it, so the overflow check is not repeated per array.
    #[inline]
    pub fn extend_one(&mut self, value: T) {
        self.raw.push(value);
    }

    /// The index the next [`push`](Self::push) will return.
    #[inline]
    pub fn next_index(&self) -> I {
        I::from_usize(self.raw.len())
    }

    /// The number of elements.
    #[inline]
    pub fn len(&self) -> usize {
        self.raw.len()
    }

    /// Whether the vector is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// The element at `id`, if any.
    #[inline]
    pub fn get(&self, id: I) -> Option<&T> {
        self.raw.get(id.index())
    }

    /// Iterates over `(index, element)` pairs in index order.
    pub fn iter_enumerated(&self) -> impl ExactSizeIterator<Item = (I, &T)> + '_ {
        self.raw.iter().enumerate().map(|(i, t)| (I::from_usize(i), t))
    }

    /// Iterates mutably over the elements in index order.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.raw.iter_mut()
    }

    /// Iterates over the elements in index order.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.raw.iter()
    }

    /// The elements as a slice.
    pub fn as_slice(&self) -> &[T] {
        &self.raw
    }
}

impl<I: Idx, T> Default for IndexVec<I, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I: Idx, T> Index<I> for IndexVec<I, T> {
    type Output = T;
    #[inline]
    fn index(&self, id: I) -> &T {
        &self.raw[id.index()]
    }
}

impl<I: Idx, T> IndexMut<I> for IndexVec<I, T> {
    #[inline]
    fn index_mut(&mut self, id: I) -> &mut T {
        &mut self.raw[id.index()]
    }
}

impl<I: Idx, T: fmt::Debug> fmt::Debug for IndexVec<I, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter_enumerated()).finish()
    }
}

impl<I: Idx, T> FromIterator<T> for IndexVec<I, T> {
    fn from_iter<It: IntoIterator<Item = T>>(iter: It) -> Self {
        IndexVec { raw: iter.into_iter().collect(), _marker: PhantomData }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::newtype_index!(
        /// Test index.
        struct TestId;
    );

    #[test]
    fn push_returns_consecutive_ids() {
        let mut v: IndexVec<TestId, &str> = IndexVec::new();
        assert_eq!(v.push("a"), TestId(0));
        assert_eq!(v.push("b"), TestId(1));
        assert_eq!(v[TestId(1)], "b");
        assert_eq!(v.next_index(), TestId(2));
        assert_eq!(v.get(TestId(2)), None);
    }
}
