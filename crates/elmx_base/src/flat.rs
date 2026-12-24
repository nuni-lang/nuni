//! Flat storage: [`Range`], a typed run of a flat array; [`Packed`], a value stored as one
//! `u32` in such an array; [`Texts`], byte strings stored end to end.

use std::marker::PhantomData;

use crate::{Idx, IndexVec, Symbol};

/// A `(start, len)` run of a flat array, typed by what it holds. In an `extra` array of `u32`s
/// a `Range<T>` holds [`Packed`] values (`len` counts `u32`s, so a range of pairs is twice as
/// long as its number of pairs); over an array of `T`s it counts `T`s ([`Range::of`]).
pub struct Range<T> {
    /// First element.
    pub start: u32,
    /// Number of `u32`s.
    pub len: u32,
    of: PhantomData<fn() -> T>,
}

impl<T> Range<T> {
    /// The range of `len` `u32`s from `start`.
    pub const fn new(start: u32, len: u32) -> Self {
        Range { start, len, of: PhantomData }
    }

    /// The range as a `usize` range.
    pub fn as_usize(self) -> std::ops::Range<usize> {
        self.start as usize..(self.start + self.len) as usize
    }

    /// The run of `array` from `start` to its end.
    pub fn since(start: usize, array: &[T]) -> Self {
        Range::new(start as u32, (array.len() - start) as u32)
    }

    /// `items` appended to `array`, as a run.
    pub fn push(array: &mut Vec<T>, items: impl IntoIterator<Item = T>) -> Self {
        let start = array.len();
        array.extend(items);
        Range::since(start, array)
    }

    /// Whether the run lies within an array of `n` elements.
    pub fn within(self, n: usize) -> bool {
        (self.start as usize).checked_add(self.len as usize).is_some_and(|end| end <= n)
    }

    /// The run's elements in `array`.
    pub fn of(self, array: &[T]) -> &[T] {
        &array[self.as_usize()]
    }
}

// By hand: derives would require `T` to implement each trait, and a range is plain data
// whatever it holds.
impl<T> Clone for Range<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Range<T> {}
impl<T> PartialEq for Range<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.start, self.len) == (other.start, other.len)
    }
}
impl<T> Eq for Range<T> {}
impl<T> std::hash::Hash for Range<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.start, self.len).hash(state);
    }
}
impl<T> Default for Range<T> {
    fn default() -> Self {
        Range::new(0, 0)
    }
}
impl<T> std::fmt::Debug for Range<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Range({}, {})", self.start, self.len)
    }
}

/// What a [`Range`] holds: a value stored as one `u32`.
pub trait Packed: Copy {
    /// The value stored as `raw`.
    fn unpack(raw: u32) -> Self;
}

impl Packed for Symbol {
    fn unpack(raw: u32) -> Self {
        Symbol::from_raw(raw)
    }
}

/// Byte strings stored end to end, addressed by `I`: entry `i` is `bytes[ends[i - 1]..ends[i]]`,
/// so a pool of any number of texts is two allocations.
#[derive(Clone, Debug)]
pub struct Texts<I: Idx> {
    bytes: Vec<u8>,
    ends: IndexVec<I, u32>,
}

impl<I: Idx> Default for Texts<I> {
    fn default() -> Self {
        Texts { bytes: Vec::new(), ends: IndexVec::new() }
    }
}

impl<I: Idx> Texts<I> {
    /// Entry `i`.
    pub fn get(&self, i: I) -> &[u8] {
        let (ends, k) = (self.ends.as_slice(), i.index());
        let start = if k == 0 { 0 } else { ends[k - 1] as usize };
        &self.bytes[start..ends[k] as usize]
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Appends `text` as a new entry, returning its index.
    pub fn push(&mut self, text: &[u8]) -> I {
        self.push_with(|bytes| bytes.extend_from_slice(text))
    }

    /// Appends the entry `write` appends to the store's bytes, returning its index: the text
    /// is written in place, never copied through a buffer of its own.
    pub fn push_with(&mut self, write: impl FnOnce(&mut Vec<u8>)) -> I {
        write(&mut self.bytes);
        self.ends.push(self.bytes.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_keeps_each_entry_apart() {
        let mut texts = Texts::<u32>::default();
        assert_eq!(texts.push(b"ab"), 0);
        assert_eq!(texts.push(b""), 1);
        assert_eq!(texts.push_with(|b| b.push(b'c')), 2);
        assert_eq!([texts.get(0), texts.get(1), texts.get(2)], [&b"ab"[..], b"", b"c"]);
        assert_eq!(texts.len(), 3);
    }
}
