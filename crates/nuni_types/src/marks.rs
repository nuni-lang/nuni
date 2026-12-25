//! Scratch sets and maps cleared in O(1) by epoch marking: a slot is in the set when its mark
//! equals the current epoch, and clearing starts a new epoch, as Elm's type descriptors carry
//! a `Mark` (`compiler/src/Type/Type.hs:157`, `nextMark`). Inference's walks and
//! instantiations use them, and so does the pattern matrix.

use std::marker::PhantomData;

use nuni_base::Idx;
use nuni_ir::TypeId;

/// What an epoch-marked set is keyed by: a position in its arrays.
pub(crate) trait Key: Copy {
    fn slot(self) -> usize;
}

impl Key for TypeId {
    #[inline]
    fn slot(self) -> usize {
        self.index()
    }
}

/// A field rank, or a pattern constructor's tag.
impl Key for u32 {
    #[inline]
    fn slot(self) -> usize {
        self as usize
    }
}

/// A set of `I`s cleared in O(1): a slot is in the set when its mark is the current epoch.
/// Clearing starts a new epoch; on wrap-around the marks are zeroed and the epoch restarts at
/// 1, so 0 (a new slot's mark) is never current.
pub(crate) struct Marks<I> {
    mark: Vec<u32>,
    epoch: u32,
    of: PhantomData<fn(I)>,
}

impl<I: Key> Marks<I> {
    pub(crate) fn new() -> Self {
        Marks { mark: Vec::new(), epoch: 1, of: PhantomData }
    }

    /// Empties the set.
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.mark.fill(0);
            self.epoch = 1;
        }
    }

    /// One more slot, not in the set.
    #[inline]
    pub(crate) fn push(&mut self) {
        self.mark.push(0);
    }

    /// At least `n` slots (the new ones not in the set).
    pub(crate) fn grow(&mut self, n: usize) {
        if self.mark.len() < n {
            self.mark.resize(n, 0);
        }
    }

    #[inline]
    pub(crate) fn contains(&self, i: I) -> bool {
        self.mark[i.slot()] == self.epoch
    }

    /// Adds `i`; returns whether it already was in the set.
    #[inline]
    pub(crate) fn insert(&mut self, i: I) -> bool {
        let epoch = self.epoch;
        let mark = &mut self.mark[i.slot()];
        let seen = *mark == epoch;
        *mark = epoch;
        seen
    }

    /// [`Marks::insert`], or `None` when `i` is past the slots.
    #[inline]
    pub(crate) fn try_insert(&mut self, i: I) -> Option<bool> {
        let epoch = self.epoch;
        let mark = self.mark.get_mut(i.slot())?;
        let seen = *mark == epoch;
        *mark = epoch;
        Some(seen)
    }
}

/// A map from `I`s to `V`s cleared in O(1): [`Marks`] with a value riding on each mark.
pub(crate) struct Marked<I, V> {
    marks: Marks<I>,
    val: Vec<V>,
}

impl<I: Key, V: Copy> Marked<I, V> {
    pub(crate) fn new() -> Self {
        Marked { marks: Marks::new(), val: Vec::new() }
    }

    /// Empties the map.
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.marks.clear();
    }

    /// One more slot, holding `fill` but unset.
    #[inline]
    pub(crate) fn push(&mut self, fill: V) {
        self.marks.push();
        self.val.push(fill);
    }

    /// At least `n` slots (the new ones holding `fill`, unset).
    pub(crate) fn grow(&mut self, n: usize, fill: V) {
        self.marks.grow(n);
        if self.val.len() < n {
            self.val.resize(n, fill);
        }
    }

    /// `i`'s value, if set since the last clear.
    #[inline]
    pub(crate) fn get(&self, i: I) -> Option<V> {
        self.marks.contains(i).then(|| self.val[i.slot()])
    }

    #[inline]
    pub(crate) fn set(&mut self, i: I, v: V) {
        self.marks.insert(i);
        self.val[i.slot()] = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrapped_epoch_forgets_every_old_mark() {
        // Slot 0 was marked at epoch 1, long ago; slot 1 at the last epoch before the wrap.
        let mut m = Marks::<u32> { mark: vec![1, u32::MAX], epoch: u32::MAX, of: PhantomData };
        m.clear();
        m.push();
        assert!(!m.contains(0), "an old mark equal to the restarted epoch");
        assert!(!m.contains(1), "a mark from the epoch before the wrap");
        assert!(!m.contains(2), "a new slot's mark (0) taken for the epoch");
        assert!(!m.insert(2));
        assert!(m.contains(2));
    }
}
