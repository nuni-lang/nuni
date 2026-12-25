//! Layouts: how a value of a monomorphic type is held (`language.md`, *Representation*), in a
//! hash-consed table, so later milestones add layouts (lambda sets, unboxed records) without a
//! format change.
//!
//! A value is an `int64_t`, a `double` or a pointer-like word. `Int`, `Char`, a union whose
//! constructors take no fields and the record of no fields are integers (a union's value is its
//! tag); a `Float` is a `double`, which a word holds by its bits wherever values are uniform
//! (an object's field, a closure's argument). Every other value is a word that is either an
//! immediate (a nullary constructor `k` of a union that
//! also has constructors with fields, `(k << 1) | 1`) or a heap object, whose header holds an
//! 8-bit tag and an 8-bit count of its pointer-like fields: a union or record past those widths
//! is a `Limit`. A small record or tuple is several of these ([`crate::shape`]).

use elmx_base::hash::FxHashMap as HashMap;
use elmx_base::{IndexVec, newtype_index};

use crate::types::UnionId;

newtype_index!(
    /// A layout in [`Layouts`].
    pub struct LayoutId;
);

/// How a value is held.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Layout {
    /// An `int64_t`.
    Int,
    /// A `double`: a `Float`.
    Float,
    /// An immediate or a pointer to a heap object.
    Ptr,
    /// The address of a pointer-like field to fill (Low's destinations), which no type has:
    /// never counted, never in an object.
    Slot,
}

/// Why a type has no layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayoutError {
    /// A union with fields and more constructors than the header's 8-bit tag holds.
    Constructors(UnionId),
    /// A constructor (union and tag) with more pointer-like fields than the header's 8-bit
    /// count holds.
    Fields(UnionId, u32),
    /// A record with more pointer-like fields than the header's 8-bit count holds.
    Record,
}

/// The program's layouts.
#[derive(Clone, Debug, Default)]
pub struct Layouts {
    table: IndexVec<LayoutId, Layout>,
    dedup: HashMap<Layout, LayoutId>,
}

impl std::ops::Index<LayoutId> for Layouts {
    type Output = Layout;

    fn index(&self, l: LayoutId) -> &Layout {
        &self.table[l]
    }
}

/// The most constructors a union with fields may have: the header's `tag` is 8 bits.
pub const MAX_CTORS: usize = 256;
/// The most pointer-like fields a heap object (a constructor or a closure) may hold: the
/// header's `scan` is 8 bits.
pub const MAX_POINTERS: usize = 255;

impl Layouts {
    /// Layout `l`, if the table has it.
    pub fn get(&self, l: LayoutId) -> Option<Layout> {
        self.table.get(l).copied()
    }

    /// The ID of `layout`.
    pub fn intern(&mut self, layout: Layout) -> LayoutId {
        *self.dedup.entry(layout).or_insert_with(|| self.table.push(layout))
    }
}
