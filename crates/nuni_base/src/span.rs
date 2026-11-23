//! Source locations and the IDs of files and modules.
//!
//! A [`Span`] is a half-open byte range in one file. Byte offsets are the only stored form;
//! line and column are derived on demand through [`crate::LineIndex`], because the two
//! consumers want different columns (Elm counts code points, an LSP counts UTF-16 units).

use crate::newtype_index;

newtype_index!(
    /// A source file in the current session.
    pub struct FileId;
);

newtype_index!(
    /// A module in the current session, assigned by the driver.
    pub struct ModuleId;
);

/// A half-open byte range `start..end` in one file.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Span {
    /// The file the range is in.
    pub file: FileId,
    /// The first byte.
    pub start: u32,
    /// One past the last byte.
    pub end: u32,
}

impl Span {
    /// Builds a span. Debug builds check `start <= end`.
    #[inline]
    pub fn new(file: FileId, start: u32, end: u32) -> Self {
        debug_assert!(start <= end, "span start {start} after end {end}");
        Span { file, start, end }
    }

    /// The length in bytes.
    #[inline]
    pub fn len(self) -> u32 {
        self.end - self.start
    }

    /// Whether the span covers no bytes.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}
