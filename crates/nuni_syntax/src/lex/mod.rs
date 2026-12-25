//! The lexer: bytes to a lossless token stream.
//!
//! Every byte of the input belongs to exactly one token, trivia included (whitespace,
//! newlines, comments, invalid bytes), so concatenating the tokens reproduces the input
//! (I1, I2). Token `i` spans `start[i]..start[i+1]`; the last entry of `start` is a sentinel
//! equal to the input length.
//!
//! The parser does not walk trivia. It reads the *significant-token view*: the index of each
//! non-trivia token (`sig`), its kind (`sig_kind`), and its Elm column with flags (`sig_col`).
//! Elm's layout rules compare only these columns (`Parse/Space.hs`), so the parser's inner loop
//! never touches text. Doc comments are significant: they are syntax in Elm.
//!
//! The token rules are elm 0.19.1's (`Parse/Variable.hs`, `Symbol.hs`, `Number.hs`,
//! `String.hs`, `Space.hs`), read as a spec:
//! - names: a lower name starts with `a`–`z` or a lowercase letter, an upper name with
//!   `A`–`Z` or an uppercase or titlecase letter, and both continue with ASCII letters, digits,
//!   `_` or any letter (the GHC `Data.Char` tables in [`crate::unicode`]); only 17 words are
//!   reserved, and only unqualified names are checked against them;
//! - operators are maximal runs of `+-/*=.<>:&|^?%!`; a run starting with `--` is a comment;
//! - numbers, strings, chars and escapes are checked as Elm checks them; every lexical error is
//!   a Syntax diagnostic, and the token still covers its bytes.
//!
//! Elm columns count characters, not bytes (`Parse/Variable.hs:308`), and a `\r` in
//! whitespace adds no column while a `\r` in a comment adds one (`Parse/Space.hs:146,170,234`).
//!
//! Name-bearing tokens are interned into a file-local table as they are lexed (architecture:
//! Symbols, phase 1). The loops step over runs of bytes with the scans below (`find`).

use nuni_base::{Diagnostic, FileId, LocalInterner, LocalSym, Phase, Span, codes};

use crate::messages::{self, Message};

use crate::SourceText;
use crate::unicode;

/// The kind of a token. Trivia kinds (whitespace, newlines, comments, tabs) come first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum TokenKind {
    /// Spaces and `\r`.
    Whitespace,
    /// One `\n`.
    Newline,
    /// A `--` comment up to (not including) the newline.
    LineComment,
    /// A `{- -}` comment, nested comments included.
    BlockComment,
    /// A tab: always an error in Elm, kept as trivia so layout is unaffected.
    Tab,

    /// A `{-| -}` documentation comment. Significant: Elm's whitespace stops at `{-|`
    /// (`Parse/Space.hs`), so a doc comment is syntax, allowed only in its slots.
    DocComment,
    /// Characters that start no token, and malformed names (`_x`, `.if`, `A.`).
    Invalid,

    /// A name starting with a lowercase letter.
    LowerName,
    /// A name starting with an uppercase letter.
    UpperName,
    /// `A.B.c`: a qualified lowercase name (the last segment may be a keyword, as in Elm).
    QualLower,
    /// `A.B.C`: a qualified uppercase name.
    QualUpper,
    /// An integer literal (decimal or `0x` hex).
    Int,
    /// A float literal.
    Float,
    /// A `"…"` string literal.
    String,
    /// A `"""…"""` string literal.
    MultiString,
    /// A `'…'` char literal.
    Char,
    /// A `[glsl| … |]` block.
    Glsl,
    /// `(`.
    LParen,
    /// `)`.
    RParen,
    /// `[`.
    LBracket,
    /// `]`.
    RBracket,
    /// `{`.
    LBrace,
    /// `}`.
    RBrace,
    /// `,`.
    Comma,
    /// `\`.
    Backslash,
    /// `_`.
    Underscore,

    // Operator characters, one token each (see the module docs): `+ - / * = . < > : & | ^ ? % !`.
    /// `+`.
    Plus,
    /// `-`.
    Minus,
    /// `/`.
    Slash,
    /// `*`.
    Star,
    /// `=`.
    Equals,
    /// `.`.
    Dot,
    /// `<`.
    Lt,
    /// `>`.
    Gt,
    /// `:`.
    Colon,
    /// `&`.
    Amp,
    /// `|`.
    Bar,
    /// `^`.
    Caret,
    /// `?`.
    Question,
    /// `%`.
    Percent,
    /// `!`.
    Bang,

    /// `module`.
    KwModule,
    /// `exposing`.
    KwExposing,
    /// `import`.
    KwImport,
    /// `as`.
    KwAs,
    /// `let`.
    KwLet,
    /// `in`.
    KwIn,
    /// `if`.
    KwIf,
    /// `then`.
    KwThen,
    /// `else`.
    KwElse,
    /// `case`.
    KwCase,
    /// `of`.
    KwOf,
    /// `type`.
    KwType,
    /// `port`.
    KwPort,
    /// `where`.
    KwWhere,
    /// `class`.
    KwClass,
    /// `instance`.
    KwInstance,
    /// `deriving`.
    KwDeriving,
    /// `do`.
    KwDo,
}

impl TokenKind {
    /// The number of kinds: [`TokenKind::KwDo`] is the last.
    pub const COUNT: usize = TokenKind::KwDo as usize + 1;

    /// Whether the parser skips this token (whitespace, newlines, comments, tabs).
    #[inline]
    pub fn is_trivia(self) -> bool {
        self < TokenKind::DocComment
    }

    /// Whether this is one operator character.
    #[inline]
    pub fn is_op_char(self) -> bool {
        (TokenKind::Plus..=TokenKind::Bang).contains(&self)
    }
}

/// The interned names of one file's name-bearing tokens, in token order: `(qualifier, name)`
/// local symbols, with [`NO_QUALIFIER`] for unqualified names. `tokens[k]` is the token index
/// of the `k`th name-bearing token. A qualified name gives `(qualifier, name)`, and the first
/// character of an operator run gives `(NO_QUALIFIER, run)` with the whole run's text (the
/// lexer's `PUNCTUATION_RUNS` carry none).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct NameSyms {
    /// Token indices of name-bearing tokens, ascending.
    pub tokens: Vec<u32>,
    /// `(qualifier, name)` per name-bearing token.
    pub syms: Vec<(u32, u32)>,
}

/// Marks an unqualified name in [`NameSyms::syms`].
pub const NO_QUALIFIER: u32 = u32::MAX;

impl NameSyms {
    /// Rewrites the file-local name IDs to session IDs (the driver's phase 2).
    pub fn remap(&mut self, remap: &nuni_base::Remap) {
        let global = |local: u32| remap.get(LocalSym::from_u32(local)).as_u32();
        for (q, n) in &mut self.syms {
            if *q != NO_QUALIFIER {
                *q = global(*q);
            }
            *n = global(*n);
        }
    }

    /// The `(qualifier, name)` of the name-bearing token at token index `token`.
    pub fn get(&self, token: u32) -> Option<(u32, u32)> {
        let k = self.tokens.binary_search(&token).ok()?;
        Some(self.syms[k])
    }

    /// [`NameSyms::get`] from a cursor: `at` is where the previous lookup landed, and is moved
    /// to this one. Canonicalization reads names in nearly ascending token order, so the search
    /// gallops a few steps from the cursor: O(1) amortized instead of a search over the file.
    pub fn get_near(&self, token: u32, at: &mut usize) -> Option<(u32, u32)> {
        let t = &self.tokens;
        let mut i = (*at).min(t.len());
        // Gallop to a window `[lo, hi)` that holds `token`'s position, then search it.
        let (lo, hi) = if i < t.len() && t[i] <= token {
            let mut step = 1;
            while i + step < t.len() && t[i + step] <= token {
                i += step;
                step *= 2;
            }
            (i, (i + step + 1).min(t.len()))
        } else {
            let mut step = 1;
            while i >= step && t[i - step] > token {
                i -= step;
                step *= 2;
            }
            (i.saturating_sub(step), i.min(t.len()))
        };
        let k = lo + t[lo..hi].binary_search(&token).ok()?;
        *at = k;
        Some(self.syms[k])
    }
}

/// The token stream of one file plus the parser's significant-token view.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Tokens {
    /// Kind of each token.
    pub kind: Vec<TokenKind>,
    /// Start offset of each token, plus a final sentinel equal to the input length.
    pub start: Vec<u32>,
    /// Token indices of significant tokens.
    pub sig: Vec<u32>,
    /// Kind of each significant token.
    pub sig_kind: Vec<TokenKind>,
    /// Per significant token: its Elm column in bits 0–30 and [`POS_ADJACENT`]. Layout needs no
    /// line-start bit: a boundary is any token at column 1 (M2-D8).
    pub sig_col: Vec<u32>,
    /// Byte ranges where a `\r` advances the Elm column: comments and single-line string and
    /// char literals (`Parse/Space.hs:170,234`, `Parse/String.hs:213`). Elsewhere (whitespace,
    /// multi-line strings) it does not. Sorted and disjoint; feeds [`nuni_base::LineIndex`].
    pub cr_ranges: Vec<(u32, u32)>,
}

/// Bit 31 of `sig_col`: the token's Elm position (row and column) equals the end
/// position of the previous significant token. Only `\r`s, which advance no column, can lie
/// between. Elm decides minus versus a negated argument, and the `(` operator-reference branch,
/// by comparing positions (`Parse/Expression.hs` `chompExprEnd`, `tuple`).
pub const POS_ADJACENT: u32 = 1 << 31;

/// Bits 0–30 of `sig_col`: the Elm column, at most a source's length.
pub const COL_MASK: u32 = POS_ADJACENT - 1;

impl Tokens {
    /// The number of tokens.
    pub fn len(&self) -> usize {
        self.kind.len()
    }

    /// Whether there are no tokens.
    pub fn is_empty(&self) -> bool {
        self.kind.is_empty()
    }

    /// The byte range of token `i`.
    #[inline]
    pub fn range(&self, i: u32) -> (u32, u32) {
        (self.start[i as usize], self.start[i as usize + 1])
    }

    /// Checks I1: tokens tile the input, each is non-empty, the sentinel is the length.
    pub fn verify(&self, len: u32) -> Result<(), String> {
        if self.start.len() != self.kind.len() + 1 {
            return Err("start must have one entry more than kind".into());
        }
        if self.start.first() != Some(&0) && !self.kind.is_empty() {
            return Err("first token must start at 0".into());
        }
        if self.start.last() != Some(&len) {
            return Err(format!("sentinel {:?} is not the length {len}", self.start.last()));
        }
        if let Some(w) = self.start.windows(2).position(|w| w[0] >= w[1]) {
            return Err(format!("token {w} is empty or out of order"));
        }
        Ok(())
    }
}

/// Everything lexing one file produces.
#[derive(Debug)]
pub struct Lexed<'s> {
    /// The tokens.
    pub tokens: Tokens,
    /// The file-local names.
    pub names: LocalInterner<'s>,
    /// Name symbols per name-bearing token.
    pub name_syms: NameSyms,
    /// Lexical diagnostics (tabs, unterminated comments and literals, invalid bytes).
    pub diagnostics: Vec<Diagnostic>,
}

/// The token of one of Elm's operator characters (`Parse/Symbol.hs` `binopCharSet`).
const fn op_kind(b: u8) -> Option<TokenKind> {
    use TokenKind::*;
    Some(match b {
        b'+' => Plus,
        b'-' => Minus,
        b'/' => Slash,
        b'*' => Star,
        b'=' => Equals,
        b'.' => Dot,
        b'<' => Lt,
        b'>' => Gt,
        b':' => Colon,
        b'&' => Amp,
        b'|' => Bar,
        b'^' => Caret,
        b'?' => Question,
        b'%' => Percent,
        b'!' => Bang,
        _ => return None,
    })
}

/// The token of a one-byte punctuation character.
fn punct_kind(b: u8) -> Option<TokenKind> {
    use TokenKind::*;
    Some(match b {
        b'(' => LParen,
        b')' => RParen,
        b'[' => LBracket,
        b']' => RBracket,
        b'{' => LBrace,
        b'}' => RBrace,
        b',' => Comma,
        b'\\' => Backslash,
        _ => return None,
    })
}

/// Whether `b` is an operator character: a table, because `run` asks of nearly every byte.
fn op_char(b: u8) -> bool {
    const OP_CHAR: [bool; 256] = {
        let mut table = [false; 256];
        let mut b = 0;
        while b < 256 {
            table[b] = op_kind(b as u8).is_some();
            b += 1;
        }
        table
    };
    OP_CHAR[b as usize]
}

/// The punctuation words Elm follows with whitespace (`word1`/`word2` then `spaces`), so a
/// `--` right after one starts a comment (`x =-- note`), where after any other run it extends
/// the operator (`+--`). `::` is one of them in patterns; `.` is not (Elm reads a field or a
/// name right after it, never whitespace).
const SPACED_WORDS: [&[u8]; 8] = [b"=", b"->", b"<-", b":", b"|", b"::", b"..", b"=>"];

/// The operator runs that are only punctuation, which no operator site reads as a name: their
/// first token carries none. `.` is one (field access, qualified names); `::` is not, being an
/// operator in expressions.
const PUNCTUATION_RUNS: [&[u8]; 7] = [b"=", b":", b"|", b"->", b".", b"..", b"=>"];

/// The 18 reserved words: Elm's 14 (`Parse/Variable.hs` `reservedWords`), those of classes and `do`. `alias`, `infix`, `effect`,
/// `left`, `right` and `non` are ordinary lower names, recognized by the parser in position.
fn keyword(s: &[u8]) -> Option<TokenKind> {
    use TokenKind::*;
    Some(match s {
        b"module" => KwModule,
        b"exposing" => KwExposing,
        b"import" => KwImport,
        b"as" => KwAs,
        b"let" => KwLet,
        b"in" => KwIn,
        b"if" => KwIf,
        b"then" => KwThen,
        b"else" => KwElse,
        b"case" => KwCase,
        b"of" => KwOf,
        b"type" => KwType,
        b"port" => KwPort,
        b"where" => KwWhere,
        b"class" => KwClass,
        b"instance" => KwInstance,
        b"deriving" => KwDeriving,
        b"do" => KwDo,
        _ => return None,
    })
}

/// The width of the character at `src[i..]` by its lead byte, as Elm steps characters
/// (`Parse/Primitives.hs` `getCharWidth`), never past the end.
fn char_width(src: &[u8], i: usize) -> usize {
    lead_width(src[i]).unwrap_or(1).min(src.len() - i)
}

/// The width a UTF-8 lead byte announces, if it is one (`0xC0`-`0xF7`).
fn lead_width(b: u8) -> Option<usize> {
    match b {
        0xC0..=0xDF => Some(2),
        0xE0..=0xEF => Some(3),
        0xF0..=0xF7 => Some(4),
        _ => None,
    }
}

/// The width of a stray character outside literals and comments: a well-formed sequence, or one
/// byte, so a malformed lead byte never swallows the token after it (the file is refused as
/// not UTF-8 anyway).
fn stray_width(src: &[u8], i: usize) -> usize {
    decode(src, i).map_or(1, |(_, w)| w)
}

/// The code point of a well-formed multi-byte UTF-8 sequence at `src[i..]`, with its width. Overlong forms, surrogates and values above U+10FFFF are refused, so
/// a name is always valid UTF-8. (Elm decodes such bytes without checking; files with malformed
/// UTF-8 in names are not specified.)
fn decode(src: &[u8], i: usize) -> Option<(u32, usize)> {
    let width = lead_width(src[i])?;
    let bytes = src.get(i..i + width)?;
    let c = std::str::from_utf8(bytes).ok()?.chars().next()?;
    Some((c as u32, width))
}

/// The width of the character at `i` if it is in a class (`ascii` for single bytes,
/// `wide` for decoded multi-byte characters), or 0.
#[inline]
fn class_width(
    src: &[u8],
    i: usize,
    ascii: impl Fn(u8) -> bool,
    wide: impl Fn(u32) -> bool,
) -> usize {
    match src.get(i) {
        Some(&b) if b < 0x80 => usize::from(ascii(b)),
        Some(_) => decode(src, i).filter(|&(c, _)| wide(c)).map_or(0, |(_, w)| w),
        None => 0,
    }
}

/// The width of a lower-name start at `i`, or 0 (`getLowerWidth`).
fn lower_start(src: &[u8], i: usize) -> usize {
    class_width(src, i, |b| b.is_ascii_lowercase(), unicode::is_lower_start)
}

/// The width of an upper-name start at `i`, or 0 (`getUpperWidth`).
fn upper_start(src: &[u8], i: usize) -> usize {
    class_width(src, i, |b| b.is_ascii_uppercase(), unicode::is_upper_start)
}

/// The width of a name-continuing character at `i`, or 0 (`getInnerWidth`).
fn inner(src: &[u8], i: usize) -> usize {
    class_width(src, i, |b| b.is_ascii_alphanumeric() || b == b'_', unicode::is_continue)
}

/// The byte scans the lexer's loops make: from `i`, the first index in `i..len` whose byte is
/// in the scan's stop set, or `len`. Each scan below names its set (`scan_tests` pins them).
fn find(src: &[u8], i: usize, stop: impl Fn(u8) -> bool) -> usize {
    src[i..].iter().position(|&b| stop(b)).map_or(src.len(), |k| i + k)
}

/// The first index whose byte is neither a space nor `\r`.
fn spaces_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| b != b' ' && b != b'\r')
}

/// The first index whose byte is not a tab.
fn tabs_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| b != b'\t')
}

/// The first index whose byte is not an operator character.
fn ops_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| !op_char(b))
}

/// The first index whose byte is not an ASCII digit.
fn digits_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| !b.is_ascii_digit())
}

/// The first index whose byte is not an ASCII hex digit.
fn hex_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| !b.is_ascii_hexdigit())
}

/// The first index whose byte is `\n`.
fn line_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| b == b'\n')
}

/// The first index whose byte is `{`, `-` or a tab (what a block comment's body must look at).
fn comment_next(src: &[u8], i: usize) -> usize {
    find(src, i, |b| matches!(b, b'{' | b'-' | b'\t'))
}

/// The first index whose byte is not an ASCII letter, digit or `_`.
fn ascii_ident_end(src: &[u8], i: usize) -> usize {
    find(src, i, |b| !(b.is_ascii_alphanumeric() || b == b'_'))
}

/// The first index whose byte is `"`, `\`, `\n`, or a UTF-8 start byte (`0xC0` and up): what a
/// string's body must look at. Start bytes are included because Elm steps over a whole
/// character by its start byte's width (`getCharWidth`), even when a later byte of it is `"`;
/// continuation bytes (`0x80`-`0xBF`) have width 1 and are skipped.
fn string_next(src: &[u8], i: usize) -> usize {
    find(src, i, |b| matches!(b, b'"' | b'\\' | b'\n') || b >= 0xC0)
}

struct Lexer<'s> {
    src: &'s [u8],
    file: FileId,
    out: Tokens,
    names: LocalInterner<'s>,
    name_syms: NameSyms,
    diags: Vec<Diagnostic>,
    /// Byte offset where the current line starts.
    line_start: usize,
    /// The first `cr_ranges` entry that does not end before `col_at` (see `elm_col`).
    cr_next: usize,
    /// The byte offset up to which the current line's column was last measured, and the
    /// column there: columns are computed incrementally, so each line is scanned once.
    col_at: usize,
    col_val: u32,
    /// Lines started so far (Elm's row, minus one).
    row: u32,
    /// The Elm position `(row, column)` where the previous significant token ended, as
    /// `Word16`s.
    prev_end: Option<(u32, u32)>,
}

impl<'s> Lexer<'s> {
    /// The end of the name-continuing characters from `i` (`chompInnerChars`): ASCII runs by
    /// scan, other characters one at a time.
    fn inner_end(&self, mut i: usize) -> usize {
        loop {
            i = ascii_ident_end(self.src, i);
            match inner(self.src, i) {
                0 => return i,
                w => i += w,
            }
        }
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.out.kind.push(kind);
        self.out.start.push(start as u32);
    }

    fn diag(&mut self, code: nuni_base::DiagCode, start: usize, end: usize, msg: Message) {
        self.diags.push(Diagnostic::error(
            Phase::Syntax,
            code,
            Span::new(self.file, start as u32, end as u32),
            msg.text(),
        ));
    }

    /// The Elm column of `at`, which is on the current line.
    fn elm_col(&mut self, at: usize) -> u32 {
        if self.col_at < self.line_start {
            self.col_at = self.line_start;
            self.col_val = 1;
        }
        // Ranges are appended in order and the lexer only moves forward, so the ones that end
        // before the measured position never matter again: skip them once, here, instead of
        // searching the whole list on every call.
        let crs = &self.out.cr_ranges;
        while self.cr_next < crs.len() && crs[self.cr_next].1 as usize <= self.col_at {
            self.cr_next += 1;
        }
        let col = nuni_base::line_index::advance_elm_col(
            self.src,
            self.col_at,
            at,
            &crs[self.cr_next..],
            self.col_val,
        );
        self.col_at = at;
        self.col_val = col;
        col
    }

    /// Notes the lines that `start..end` (a token's text) begins.
    fn lines_in(&mut self, start: usize, end: usize) {
        let text = &self.src[start..end];
        let n = text.iter().filter(|&&c| c == b'\n').count();
        if n > 0 {
            self.row = self.row.wrapping_add(n as u32);
            let last = text.iter().rposition(|&c| c == b'\n').expect("a newline");
            self.line_start = start + last + 1;
        }
    }

    /// Records the token just pushed (spanning `start..end`) in the significant view.
    fn significant(&mut self, kind: TokenKind, start: usize, end: usize) {
        let idx = self.out.kind.len() as u32 - 1;
        let col = self.elm_col(start);
        let pos = (self.row, col);
        let mut bits = col & COL_MASK;
        if self.prev_end == Some(pos) {
            bits |= POS_ADJACENT;
        }
        self.out.sig.push(idx);
        self.out.sig_kind.push(kind);
        self.out.sig_col.push(bits);
        // The token's end position: multi-line tokens (doc comments, `"""` strings) move the
        // line on.
        self.lines_in(start, end);
        let end_col = self.elm_col(end);
        self.prev_end = Some((self.row, end_col));
    }

    /// Pushes a significant token `start..end`.
    fn token(&mut self, kind: TokenKind, start: usize, end: usize) {
        self.push(kind, start);
        self.significant(kind, start, end);
    }

    /// Gives the token just pushed the name `(qual, name)`.
    fn intern_name(&mut self, qual: u32, name: &'s str) {
        let name = self.names.intern(name);
        self.name_syms.tokens.push(self.out.kind.len() as u32 - 1);
        self.name_syms.syms.push((qual, LocalSym::as_u32(name)));
    }

    /// Interns the name of the token just pushed, spanning `start..end`.
    fn name(&mut self, kind: TokenKind, start: usize, end: usize) {
        let src = self.src;
        // Names are built from ASCII and well-formed UTF-8 sequences only (see `decode`).
        let s = std::str::from_utf8(&src[start..end]).expect("names are well-formed UTF-8");
        match kind {
            TokenKind::QualLower | TokenKind::QualUpper => {
                let dot = s.rfind('.').expect("a qualified name has a dot");
                let q = self.names.intern(&s[..dot]).as_u32();
                self.intern_name(q, &s[dot + 1..]);
            }
            _ => self.intern_name(NO_QUALIFIER, s),
        }
    }

    fn tab_diag(&mut self, start: usize, end: usize) {
        self.diag(codes::TAB, start, end, messages::TAB);
    }

    fn run(&mut self) {
        let src = self.src;
        let n = src.len();
        let mut i = 0;
        while i < n {
            let start = i;
            let b = src[i];
            match b {
                b'\n' => {
                    i += 1;
                    self.push(TokenKind::Newline, start);
                    self.row = self.row.wrapping_add(1);
                    self.line_start = i;
                }
                b' ' | b'\r' => {
                    i = spaces_end(src, i);
                    self.push(TokenKind::Whitespace, start);
                }
                b'\t' => {
                    i = tabs_end(src, i);
                    self.push(TokenKind::Tab, start);
                    self.tab_diag(start, i);
                }
                b'-' if src.get(i + 1) == Some(&b'-') => {
                    i = line_end(src, i);
                    self.push(TokenKind::LineComment, start);
                    self.out.cr_ranges.push((start as u32, i as u32));
                }
                b'{' if src.get(i + 1) == Some(&b'-') => self.block_comment(&mut i),
                b'[' if src[i..].starts_with(b"[glsl|") => self.glsl(&mut i),
                b'_' => {
                    i += 1;
                    if inner(src, i) > 0 {
                        // `_x`: Elm rejects a name starting with `_` everywhere
                        // (`Parse/Pattern.hs` `PWildcardNotVar`; `Var.lower` fails on `_`).
                        i = self.inner_end(i);
                        self.token(TokenKind::Invalid, start, i);
                        self.diag(codes::BAD_NAME, start, i, messages::UNDERSCORE_NAME);
                    } else {
                        self.token(TokenKind::Underscore, start, i);
                    }
                }
                b'0'..=b'9' => {
                    let kind = self.number(&mut i);
                    self.token(kind, start, i);
                }
                b'"' => self.string(&mut i),
                b'\'' => self.char_literal(&mut i),
                _ if op_char(b) => self.operator_run(&mut i),
                _ => {
                    if let Some(kind) = punct_kind(b) {
                        i += 1;
                        self.token(kind, start, i);
                    } else if lower_start(src, i) > 0 {
                        self.lower(&mut i);
                    } else if upper_start(src, i) > 0 {
                        self.upper(&mut i);
                    } else {
                        // One invalid character.
                        i += stray_width(src, i);
                        self.token(TokenKind::Invalid, start, i);
                        self.diag(codes::INVALID_CHARACTER, start, i, messages::INVALID_CHARACTER);
                    }
                }
            }
        }
        self.out.start.push(n as u32);
    }

    /// A run of operator characters at `*i`, one token per character.
    ///
    /// Elm groups operator characters by context: at an operator site it takes the maximal run
    /// (`Parse/Symbol.hs` `chompOps`, so `+--` and `|.` are operators), while at a punctuation
    /// site it matches exactly the characters it needs and the next one may start a term (`x=-1`,
    /// `\y->-y`, `g=.name`; `word1`/`word2` in `Parse/Declaration.hs` and `Expression.hs`). A
    /// context-free lexer cannot decide which, so each character is its own token and the parser
    /// groups byte-adjacent ones. The run's first token carries the whole run's name, for the
    /// operator sites.
    ///
    /// A `--` inside a run is a comment when what precedes it in the run is a punctuation word
    /// Elm follows with whitespace ([`SPACED_WORDS`]), as in `x =-- note`;
    /// otherwise it belongs to the operator (`a +-- b` is the operator `+--`). Either way the
    /// first token's name is the *uncut* run, Elm's `chompOps` from that character: at an
    /// operator site `1 ::-- c` is then the unknown operator `::--` (a Names error), as in Elm,
    /// while punctuation sites ignore the name.
    fn operator_run(&mut self, i: &mut usize) {
        let src = self.src;
        let start = *i;
        let uncut = ops_end(src, start);
        let end = (start + 1..uncut)
            .find(|&k| src[k..].starts_with(b"--") && SPACED_WORDS.contains(&&src[start..k]))
            .unwrap_or(uncut);
        for at in start..end {
            self.token(op_kind(src[at]).expect("an operator character"), at, at + 1);
            if at == start && !PUNCTUATION_RUNS.contains(&&src[start..uncut]) {
                let run = std::str::from_utf8(&src[start..uncut]).expect("ASCII");
                self.intern_name(NO_QUALIFIER, run);
            }
        }
        *i = end;
    }

    /// A lower name or a keyword at `*i`.
    fn lower(&mut self, i: &mut usize) {
        let start = *i;
        *i = self.inner_end(start + lower_start(self.src, start));
        match keyword(&self.src[start..*i]) {
            Some(k) => self.token(k, start, *i),
            None => {
                self.token(TokenKind::LowerName, start, *i);
                self.name(TokenKind::LowerName, start, *i);
            }
        }
    }

    /// An upper name, possibly qualified (`A.B.C`, `A.B.c`), at `*i` (`Var.foreignAlpha`,
    /// `foreignUpper`). The last lower segment may be a keyword: Elm checks reserved words only
    /// on unqualified names. A dot after an upper segment that no name follows is an error in
    /// every position Elm parses an upper name.
    fn upper(&mut self, i: &mut usize) {
        let src = self.src;
        let start = *i;
        *i = self.inner_end(start + upper_start(src, start));
        let mut kind = TokenKind::UpperName;
        while src.get(*i) == Some(&b'.') {
            if let w @ 1.. = upper_start(src, *i + 1) {
                *i = self.inner_end(*i + 1 + w);
                kind = TokenKind::QualUpper;
            } else if let w @ 1.. = lower_start(src, *i + 1) {
                *i = self.inner_end(*i + 1 + w);
                kind = TokenKind::QualLower;
                break;
            } else {
                let dot = *i;
                *i += 1;
                self.token(TokenKind::Invalid, start, *i);
                self.diag(codes::BAD_NAME, dot, *i, messages::MISSING_NAME_AFTER_DOT);
                return;
            }
        }
        self.token(kind, start, *i);
        self.name(kind, start, *i);
    }

    /// A `[glsl| … |]` block at `*i` (rare: kept out of `run`'s loop).
    #[inline(never)]
    fn glsl(&mut self, i: &mut usize) {
        let src = self.src;
        let start = *i;
        let body = start + b"[glsl|".len();
        let close = src[body..].windows(2).position(|w| w == b"|]");
        *i = close.map_or(src.len(), |k| body + k + 2);
        let unclosed = close.is_none().then_some(messages::UNCLOSED_GLSL);
        self.literal(TokenKind::Glsl, start, *i, true, unclosed);
    }

    /// Pushes the literal `start..end` (a string, char or GLSL block), reporting it `unclosed`.
    /// Where `cr_counts`, a `\r` in it advances the column: that range is recorded before the
    /// token's end column is measured (`significant`), which reads it.
    fn literal(
        &mut self,
        kind: TokenKind,
        start: usize,
        end: usize,
        cr_counts: bool,
        unclosed: Option<Message>,
    ) {
        self.push(kind, start);
        if cr_counts {
            self.out.cr_ranges.push((start as u32, end as u32));
        }
        self.significant(kind, start, end);
        if let Some(msg) = unclosed {
            self.diag(codes::UNTERMINATED_LITERAL, start, end, msg);
        }
    }

    /// A `{- -}` or `{-| -}` comment at `*i`.
    fn block_comment(&mut self, i: &mut usize) {
        let src = self.src;
        let n = src.len();
        let start = *i;
        let doc = src.get(*i + 2) == Some(&b'|');
        *i += 2;
        let mut depth = 1u32;
        let mut tabs: Option<usize> = None;
        while *i < n && depth > 0 {
            // Skip to the next byte that matters; a pending run of tabs ends before it.
            let next = comment_next(src, *i);
            if next > *i {
                if let Some(t) = tabs.take() {
                    self.tab_diag(t, *i);
                }
                *i = next;
                continue;
            }
            if src[*i] == b'{' && src.get(*i + 1) == Some(&b'-') {
                depth += 1;
                *i += 2;
            } else if src[*i] == b'-' && src.get(*i + 1) == Some(&b'}') {
                depth -= 1;
                *i += 2;
            } else {
                // Elm rejects tabs inside block and doc comments (`MultiTab`,
                // `Parse/Space.hs:221`); report each run of tabs once.
                if src[*i] == b'\t' && tabs.is_none() {
                    tabs = Some(*i);
                } else if src[*i] != b'\t'
                    && let Some(t) = tabs.take()
                {
                    self.tab_diag(t, *i);
                }
                *i += 1;
            }
        }
        if let Some(t) = tabs {
            self.tab_diag(t, *i);
        }
        let end = *i;
        self.out.cr_ranges.push((start as u32, end as u32));
        if doc {
            self.push(TokenKind::DocComment, start);
            self.significant(TokenKind::DocComment, start, end);
        } else {
            self.push(TokenKind::BlockComment, start);
            // A newline inside the comment starts a new line for layout purposes.
            self.lines_in(start, end);
        }
        if depth > 0 {
            self.diag(codes::UNTERMINATED_COMMENT, start, end, messages::UNCLOSED_BLOCK_COMMENT);
        }
    }

    /// Lexes a number at `*i` as Elm does (`Parse/Number.hs`): decimal digits with an optional
    /// fraction and exponent, or `0x` hex digits. A number must not run into a name character,
    /// `1.` needs a digit after the dot, `01` has a leading zero, and an exponent needs digits;
    /// each is a Syntax error at the offending character.
    fn number(&mut self, i: &mut usize) -> TokenKind {
        let src = self.src;
        let n = src.len();
        let start = *i;
        let bad = |lx: &mut Self, at: usize, msg: Message| {
            lx.diag(codes::BAD_NUMBER, at, (at + 1).min(n), msg);
        };
        if src[*i] == b'0' && src.get(*i + 1) == Some(&b'x') {
            *i += 2;
            // `chompHex` accumulates in a 64-bit `Int`: a digit that wraps the value to -1 ends
            // the literal before it, and any other negative value is an error, as is a name
            // character after the digits or no digit at all.
            let mut acc: i64 = -1;
            loop {
                let d = match src.get(*i) {
                    Some(&c) if c.is_ascii_hexdigit() => {
                        (c as char).to_digit(16).expect("hex") as i64
                    }
                    _ => {
                        if inner(src, *i) > 0 {
                            bad(self, *i, messages::NUMBER_RUNS_INTO_NAME);
                        } else if acc < 0 {
                            bad(self, *i, messages::MISSING_HEX_DIGITS);
                        }
                        return TokenKind::Int;
                    }
                };
                let next = acc.max(0).wrapping_mul(16).wrapping_add(d);
                if next == -1 {
                    return TokenKind::Int;
                }
                if next < 0 {
                    bad(self, *i, messages::HEX_TOO_LARGE);
                    *i = hex_end(src, *i + 1);
                    return TokenKind::Int;
                }
                acc = next;
                *i += 1;
            }
        }
        if src[*i] == b'0' && src.get(*i + 1).is_some_and(u8::is_ascii_digit) {
            bad(self, *i + 1, messages::LEADING_ZERO);
            *i = digits_end(src, *i + 1);
            return TokenKind::Int;
        }
        *i = digits_end(src, *i);
        let mut kind = TokenKind::Int;
        // `chompZero`: after a lone `0`, only `x`, `.` or a non-name character may follow, so
        // `0e5` is an error, unlike `1e5`.
        if *i == start + 1 && src[start] == b'0' && src.get(*i).is_some_and(|&b| b != b'.') {
            if inner(src, *i) > 0 {
                bad(self, *i, messages::NUMBER_RUNS_INTO_NAME);
            }
            return kind;
        }
        if src.get(*i) == Some(&b'.') {
            if src.get(*i + 1).is_some_and(u8::is_ascii_digit) {
                *i = digits_end(src, *i + 1);
                kind = TokenKind::Float;
            } else {
                bad(self, *i, messages::MISSING_FRACTION_DIGIT);
                return kind;
            }
        }
        if matches!(src.get(*i), Some(b'e' | b'E')) {
            let mut j = *i + 1;
            if matches!(src.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if src.get(j).is_some_and(u8::is_ascii_digit) {
                *i = digits_end(src, j);
                return TokenKind::Float;
            }
            bad(self, *i, messages::MISSING_EXPONENT_DIGITS);
            *i += 1;
            return TokenKind::Float;
        }
        if inner(src, *i) > 0 {
            bad(self, *i, messages::NUMBER_RUNS_INTO_NAME);
        }
        kind
    }

    /// An escape after the `\` at `at` (`Parse/String.hs` `eatEscape`): returns its end, and
    /// reports a bad one. `None` at end of file.
    fn escape(&mut self, at: usize) -> Option<usize> {
        let src = self.src;
        match src.get(at + 1)? {
            b'n' | b'r' | b't' | b'"' | b'\'' | b'\\' => Some(at + 2),
            b'u' => {
                // `\u{XXXX}`: 4 to 6 hex digits, at most 0x10FFFF.
                let open = at + 2;
                if src.get(open) != Some(&b'{') {
                    self.diag(
                        codes::BAD_ESCAPE,
                        at,
                        open.min(src.len()),
                        messages::MISSING_UNICODE_BRACE,
                    );
                    return Some(open.min(src.len()));
                }
                let j = hex_end(src, open + 1);
                let digits = j - open - 1;
                let close_ok = src.get(j) == Some(&b'}');
                let code =
                    u32::from_str_radix(std::str::from_utf8(&src[open + 1..j]).expect("hex"), 16)
                        .unwrap_or(u32::MAX);
                if !close_ok || !(4..=6).contains(&digits) || code > 0x10FFFF {
                    self.diag(
                        codes::BAD_ESCAPE,
                        at,
                        j.min(src.len()),
                        messages::BAD_UNICODE_ESCAPE,
                    );
                }
                Some(if close_ok { j + 1 } else { j })
            }
            // A `\` at a line end: the bad escape stops before the newline, so a single-line
            // literal still ends on its line.
            b'\n' => {
                self.diag(codes::BAD_ESCAPE, at, at + 1, messages::UNKNOWN_ESCAPE);
                Some(at + 1)
            }
            _ => {
                let end = (at + 1 + char_width(src, at + 1)).min(src.len());
                self.diag(codes::BAD_ESCAPE, at, end, messages::UNKNOWN_ESCAPE);
                Some(end)
            }
        }
    }

    /// A string literal at `*i`: `"…"` on one line, or `"""…"""`.
    fn string(&mut self, i: &mut usize) {
        let src = self.src;
        let n = src.len();
        let start = *i;
        let multi = src[*i..].starts_with(b"\"\"\"");
        *i += if multi { 3 } else { 1 };
        let closed = loop {
            if *i >= n {
                break false;
            }
            let next = string_next(src, *i);
            if next > *i {
                *i = next;
                continue;
            }
            match src[*i] {
                b'\\' => match self.escape(*i) {
                    Some(e) => *i = e,
                    None => {
                        *i = n;
                        break false;
                    }
                },
                b'"' if !multi => {
                    *i += 1;
                    break true;
                }
                b'"' if src[*i..].starts_with(b"\"\"\"") => {
                    *i += 3;
                    break true;
                }
                b'\n' if !multi => break false,
                _ => *i += char_width(src, *i),
            }
        };
        let kind = if multi { TokenKind::MultiString } else { TokenKind::String };
        // A `\r` adds a column in a single-line string but not in a `"""` one
        // (`Parse/String.hs`).
        let unclosed = (!closed).then_some(messages::UNCLOSED_STRING);
        self.literal(kind, start, *i, !multi, unclosed);
    }

    /// A char literal at `*i`: exactly one character or escape between `'`s
    /// (`Parse/String.hs` `character`).
    fn char_literal(&mut self, i: &mut usize) {
        let src = self.src;
        let n = src.len();
        let start = *i;
        *i += 1;
        let mut chars = 0;
        let closed = loop {
            if *i >= n {
                break false;
            }
            match src[*i] {
                b'\'' => {
                    *i += 1;
                    break true;
                }
                b'\n' => break false,
                b'\\' => match self.escape(*i) {
                    Some(e) => {
                        *i = e;
                        chars += 1;
                    }
                    None => {
                        *i = n;
                        break false;
                    }
                },
                _ => {
                    *i += char_width(src, *i);
                    chars += 1;
                }
            }
        };
        let unclosed = (!closed).then_some(messages::UNCLOSED_CHAR);
        self.literal(TokenKind::Char, start, *i, true, unclosed);
        if closed && chars != 1 {
            self.diag(codes::BAD_CHAR, start, *i, messages::CHAR_NOT_ONE);
        }
    }
}

/// Lexes `src`. Never fails: problems are reported as diagnostics and invalid bytes become
/// [`TokenKind::Invalid`] tokens.
pub fn lex<'s>(src: &'s SourceText, file: FileId) -> Lexed<'s> {
    let bytes = src.bytes();
    let mut lx = Lexer {
        src: bytes,
        file,
        out: Tokens::default(),
        names: LocalInterner::new(),
        name_syms: NameSyms::default(),
        diags: Vec::new(),
        line_start: 0,
        col_at: 0,
        cr_next: 0,
        col_val: 1,
        row: 0,
        prev_end: None,
    };
    lx.run();
    // Elm 0.19.1 reads source files as UTF-8 and refuses any other file before parsing
    // (`lex.encoding.utf8`): one diagnostic, at the first malformed byte.
    if let Err(e) = std::str::from_utf8(bytes) {
        let at = e.valid_up_to();
        let end = at + e.error_len().unwrap_or(bytes.len() - at);
        lx.diag(codes::NOT_UTF8, at, end, messages::NOT_UTF8);
    }
    debug_assert_eq!(lx.out.verify(bytes.len() as u32), Ok(()));
    Lexed { tokens: lx.out, names: lx.names, name_syms: lx.name_syms, diagnostics: lx.diags }
}

#[cfg(test)]
mod scan_tests {
    type ScanFn = fn(&[u8], usize) -> usize;

    /// The bytes each scan stops at, written out independently of the scans: `class` lists
    /// them, or, for a scan that stops at everything outside a small class (`complement`), the
    /// class it runs over.
    fn stop_set(class: &[u8], complement: bool) -> [bool; 256] {
        let mut set = [complement; 256];
        for &b in class {
            set[b as usize] = !complement;
        }
        set
    }

    /// Each scan stops exactly at its stop set: a byte in the set stops it where it stands, a
    /// byte outside it is stepped over, whether it comes first or after a run; with no stop
    /// the scan returns the length. Every scan starts at 1, after a byte of its stop set, so a
    /// scan that ignored its start would stop at 0. (I1 checks only that tokens tile, which a
    /// scan stopping early inside a string would still satisfy.)
    #[test]
    fn scans_stop_exactly_at_their_stop_sets() {
        let ident: Vec<u8> =
            (b'a'..=b'z').chain(b'A'..=b'Z').chain(b'0'..=b'9').chain(*b"_").collect();
        let string: Vec<u8> = b"\"\\\n".iter().copied().chain(0xC0..=0xFF).collect();
        let cases: [(&str, ScanFn, [bool; 256]); 9] = [
            ("spaces_end", super::spaces_end, stop_set(b" \r", true)),
            ("tabs_end", super::tabs_end, stop_set(b"\t", true)),
            ("ops_end", super::ops_end, stop_set(b"+-/*=.<>:&|^?%!", true)),
            ("digits_end", super::digits_end, stop_set(b"0123456789", true)),
            ("hex_end", super::hex_end, stop_set(b"0123456789abcdefABCDEF", true)),
            ("line_end", super::line_end, stop_set(b"\n", false)),
            ("comment_next", super::comment_next, stop_set(b"{-\t", false)),
            ("ascii_ident_end", super::ascii_ident_end, stop_set(&ident, true)),
            ("string_next", super::string_next, stop_set(&string, false)),
        ];
        for (name, scan, stops) in cases {
            // A filler byte the scan runs over, and one it stops at.
            let fill = (0..=255u8).find(|&b| !stops[b as usize]).unwrap();
            let stop = (0..=255u8).find(|&b| stops[b as usize]).unwrap();
            for b in 0..=255u8 {
                for prefix in [0usize, 1, 5] {
                    let mut bytes = vec![stop];
                    bytes.extend(vec![fill; prefix]);
                    bytes.push(b);
                    bytes.extend([fill; 3]);
                    let want = if stops[b as usize] { 1 + prefix } else { bytes.len() };
                    assert_eq!(scan(&bytes, 1), want, "{name}: byte {b:#04x} after {prefix}");
                }
            }
        }
    }
}
