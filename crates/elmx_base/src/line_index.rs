//! Byte offset → (line, column) conversion.
//!
//! Lines are separated by `\n` only. Two column conventions are served:
//!
//! - **Elm column** (1-based), used for parity with elm 0.19.1. Elm's parser advances the
//!   column by one per *character*, whatever its UTF-8 width (`Parse/Variable.hs:308`), with
//!   one exception: a `\r` in whitespace adds nothing (`Parse/Space.hs:146`), while a `\r`
//!   inside a comment or a single-line string or char literal adds one
//!   (`Parse/Space.hs:170,234`, `Parse/String.hs:213`). Telling them apart needs those
//!   ranges, which the lexer supplies (`Tokens::cr_ranges`).
//! - **UTF-16 column** (0-based), the LSP default.
//!
//! Bytes that are not valid UTF-8 count as one character each, except continuation bytes
//! (`0b10xx_xxxx`), which never start a character.
//!
//! Construction is O(n). A lookup is a binary search for the line plus a scan of the line
//! prefix, O(log lines + column). Lines longer than [`CHECKPOINT`] bytes keep the Elm column
//! every [`CHECKPOINT`] bytes, so an Elm lookup scans at most that much: many diagnostics on
//! one very long line (the S5 10 MB line) stay linear in total.

/// Advances an Elm column from byte `from` to byte `to` of one line, starting at `col`:
/// one per character, except a `\r` outside `cr_ranges` (sorted, disjoint, half-open). The
/// lexer calls this incrementally with its own cursor, and [`LineIndex::elm_position`] from
/// the line start, so layout and reported positions follow one rule.
///
/// Two counts, not one pass deciding per byte: the character starts other than `\r` (a
/// branch-free count the compiler vectorizes; 14.7% of the corpus lexing as a byte loop, E4
/// guard), then the `\r`s inside the ranges that overlap the span (usually none).
pub fn advance_elm_col(
    text: &[u8],
    from: usize,
    to: usize,
    cr_ranges: &[(u32, u32)],
    col: u32,
) -> u32 {
    let starts = |b: u8| b & 0b1100_0000 != 0b1000_0000 && b != b'\r';
    let mut n = text[from..to].iter().filter(|&&b| starts(b)).count();
    let first = cr_ranges.partition_point(|&(_, e)| (e as usize) <= from);
    for &(s, e) in &cr_ranges[first..] {
        if s as usize >= to {
            break;
        }
        let span = (s as usize).max(from)..(e as usize).min(to);
        n += text[span].iter().filter(|&&b| b == b'\r').count();
    }
    col + n as u32
}

/// The spacing, in bytes, of the Elm-column checkpoints on long lines.
pub const CHECKPOINT: usize = 4096;

/// Maps byte offsets of one file to lines and columns.
#[derive(Clone, Debug)]
pub struct LineIndex {
    /// Byte offset of the first byte of each line.
    line_starts: Vec<u32>,
    /// Sorted, disjoint, half-open byte ranges where a `\r` advances the column.
    cr_ranges: Vec<(u32, u32)>,
    /// `(offset, Elm column)` every [`CHECKPOINT`] bytes from the start of each longer line,
    /// sorted by offset.
    checkpoints: Vec<(u32, u32)>,
}

/// A 1-based line and Elm column.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ElmPosition {
    /// 1-based line.
    pub line: u32,
    /// 1-based Elm column.
    pub col: u32,
}

impl LineIndex {
    /// Builds the index for `text`. `cr_ranges` are the ranges where a `\r` advances the
    /// column (comments and single-line string and char literals; see the lexer's
    /// `cr_ranges`). They must be sorted and disjoint.
    pub fn new(text: &[u8], cr_ranges: &[(u32, u32)]) -> Self {
        debug_assert!(cr_ranges.windows(2).all(|w| w[0].1 <= w[1].0));
        let mut line_starts = vec![0u32];
        line_starts.extend(
            text.iter()
                .enumerate()
                .filter(|&(_, &b)| b == b'\n')
                .map(|(i, _)| u32::try_from(i + 1).expect("file under 4 GiB")),
        );
        let mut checkpoints = Vec::new();
        let ends = line_starts.iter().skip(1).map(|&s| s as usize - 1).chain([text.len()]);
        for (&start, end) in line_starts.iter().zip(ends) {
            let (mut at, mut col) = (start as usize, 1);
            while end - at > CHECKPOINT {
                col = advance_elm_col(text, at, at + CHECKPOINT, cr_ranges, col);
                at += CHECKPOINT;
                checkpoints.push((at as u32, col));
            }
        }
        LineIndex { line_starts, cr_ranges: cr_ranges.to_vec(), checkpoints }
    }

    /// The 0-based line containing `offset`.
    fn line_of(&self, offset: u32) -> usize {
        self.line_starts.partition_point(|&s| s <= offset) - 1
    }

    /// The Elm position of `offset` in `text` (the text the index was built from).
    pub fn elm_position(&self, text: &[u8], offset: u32) -> ElmPosition {
        let line = self.line_of(offset);
        let start = self.line_starts[line];
        // The last checkpoint at or before `offset` on this line, else the line start.
        let k = self.checkpoints.partition_point(|&(o, _)| o <= offset);
        let (from, col) = match k.checked_sub(1).map(|i| self.checkpoints[i]) {
            Some((o, c)) if o >= start => (o, c),
            _ => (start, 1),
        };
        let col = advance_elm_col(text, from as usize, offset as usize, &self.cr_ranges, col);
        ElmPosition { line: line as u32 + 1, col }
    }

    /// The 0-based line and UTF-16 column of `offset`.
    pub fn utf16_position(&self, text: &[u8], offset: u32) -> (u32, u32) {
        let line = self.line_of(offset);
        let start = self.line_starts[line] as usize;
        let prefix = &text[start..offset as usize];
        let col: usize = String::from_utf8_lossy(prefix).chars().map(char::len_utf16).sum();
        (line as u32, col as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(text: &str, comments: &[(u32, u32)], offset: u32) -> (u32, u32) {
        let idx = LineIndex::new(text.as_bytes(), comments);
        let p = idx.elm_position(text.as_bytes(), offset);
        (p.line, p.col)
    }

    #[test]
    fn counts_code_points_not_bytes() {
        // "é" is two bytes but one column.
        assert_eq!(pos("x = \"é\" y", &[], 9), (1, 9));
    }

    #[test]
    fn cr_in_whitespace_adds_no_column() {
        // `x =\r y`: the `y` is at byte 5; the `\r` (byte 3) is whitespace.
        assert_eq!(pos("x =\r y", &[], 5), (1, 5));
    }

    #[test]
    fn cr_in_comment_adds_one_column() {
        // `{-\r-} y`: the `\r` at byte 2 is inside the comment 0..5.
        assert_eq!(pos("{-\r-} y", &[(0, 5)], 6), (1, 7));
    }

    #[test]
    fn lines_split_on_newline_only() {
        assert_eq!(pos("a\nbc\nd", &[], 5), (3, 1));
        assert_eq!(pos("a\nbc\nd", &[], 3), (2, 2));
    }

    #[test]
    fn long_lines_agree_with_a_scan_from_the_line_start() {
        // Multi-byte characters straddle checkpoints, and a comment's `\r`s count.
        let mut text = String::from("ab\n");
        for i in 0..5 * CHECKPOINT {
            text.push(match i % 7 {
                0 => 'é',
                1 => '\r',
                2 => '😀',
                _ => 'x',
            });
        }
        text.push_str("\nz");
        let crs = [(100, 2 * CHECKPOINT as u32 + 13)];
        let idx = LineIndex::new(text.as_bytes(), &crs);
        assert!(!idx.checkpoints.is_empty());
        for offset in (0..text.len() as u32).step_by(97).chain([text.len() as u32 - 1]) {
            let line = idx.line_of(offset);
            let start = idx.line_starts[line] as usize;
            let want = advance_elm_col(text.as_bytes(), start, offset as usize, &crs, 1);
            assert_eq!(idx.elm_position(text.as_bytes(), offset).col, want, "offset {offset}");
        }
    }

    #[test]
    fn elm_columns_follow_the_rule_by_hand() {
        // (text, from, to, `\r` ranges, expected advance), counted by hand: one per character
        // start (invalid bytes too, continuation bytes never), a `\r` only inside a range.
        type Case = (&'static [u8], usize, usize, &'static [(u32, u32)], u32);
        let cases: &[Case] = &[
            (b"abc", 0, 3, &[], 3),
            ("a\u{e9}b".as_bytes(), 0, 4, &[], 3),
            ("\u{1F600}x".as_bytes(), 0, 5, &[], 2),
            (b"a\rb", 0, 3, &[], 2),
            (b"a\rb", 0, 3, &[(1, 2)], 3),
            (b"\r\r\r\r", 0, 4, &[(1, 3)], 2),
            (b"\r\r\r\r", 2, 4, &[(1, 3)], 1),
            (b"\r\r\r\r", 0, 4, &[(0, 1), (3, 9)], 2),
            (b"x\xffy\x80z", 0, 5, &[], 4),
            (b"xyz", 1, 1, &[], 0),
        ];
        for &(text, from, to, crs, want) in cases {
            assert_eq!(advance_elm_col(text, from, to, crs, 7), 7 + want, "{text:?} {from}..{to}");
        }
    }

    #[test]
    fn utf16_counts_surrogate_pairs() {
        let text = "😀x";
        let idx = LineIndex::new(text.as_bytes(), &[]);
        assert_eq!(idx.utf16_position(text.as_bytes(), 4), (0, 2));
    }
}
