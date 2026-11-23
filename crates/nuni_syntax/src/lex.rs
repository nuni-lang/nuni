//! The lexer: bytes to a lossless token stream.
//!
//! Every byte of the input belongs to exactly one token, trivia included (whitespace,
//! newlines, comments, invalid bytes), so concatenating the tokens reproduces the input
//! (I1, I2). Token `i` spans `start[i]..start[i+1]`; the last entry of `start` is a sentinel
//! equal to the input length.
//!
//! The parser does not walk trivia. It reads the *significant-token view*: the index of each
//! non-trivia token (`sig`), its kind (`sig_kind`), and its Elm column with bit 31 set when it
//! is the first significant token on its line (`sig_col`). Elm's layout rules compare only
//! these columns (`Parse/Space.hs`), so the parser's inner loop never touches text.
//!
//! Elm columns count characters, not bytes (`Parse/Variable.hs:308`), and a `\r` in
//! whitespace adds no column while a `\r` in a comment adds one (`Parse/Space.hs:146,170,234`).
//!
//! The lexer is context-free: everything the parser needs to decide (negation by adjacency,
//! field access, qualified names) is visible from token kinds and adjacency. This milestone's
//! lexer is scalar; the SIMD block classifier (architecture D4) comes in M2 with this lexer
//! as its oracle.
//!
//! Name-bearing tokens (lower and upper names, qualified names) are interned into a
//! file-local table as they are lexed (architecture: Symbols, phase 1), together with their
//! dotted qualifier prefix.

use nuni_base::{Diagnostic, FileId, LocalInterner, LocalSym, Phase, Span, codes};

use crate::SourceText;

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
    /// A `{-| -}` documentation comment.
    DocComment,
    /// A tab: always an error in Elm, kept as trivia so layout is unaffected.
    Tab,
    /// Bytes that start no token.
    Invalid,

    /// A name starting with a lowercase letter or `_` (a lone `_` is [`Underscore`](Self::Underscore)).
    LowerName,
    /// A name starting with an uppercase letter.
    UpperName,
    /// `A.B.c`: a qualified lowercase name.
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
    /// An operator other than the reserved ones below.
    Operator,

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
    /// `=`.
    Equals,
    /// `->`.
    Arrow,
    /// `:`.
    Colon,
    /// `|`.
    Bar,
    /// `\`.
    Backslash,
    /// `.`.
    Dot,
    /// `..`.
    DotDot,
    /// `_`.
    Underscore,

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
    /// `alias`.
    KwAlias,
    /// `port`.
    KwPort,
    /// `where`.
    KwWhere,
    /// `infix`.
    KwInfix,
    /// `effect`.
    KwEffect,
}

impl TokenKind {
    /// Whether this token carries a name in [`NameSyms`].
    #[inline]
    pub fn is_name(self) -> bool {
        matches!(
            self,
            TokenKind::LowerName
                | TokenKind::UpperName
                | TokenKind::QualLower
                | TokenKind::QualUpper
        )
    }
}

/// The interned names of one file's name-bearing tokens, in token order: `(qualifier, name)`
/// local symbols, with [`NO_QUALIFIER`] for unqualified names. `tokens[k]` is the token index
/// of the `k`th name-bearing token.
#[derive(Clone, Debug, Default)]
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
}

/// The token stream of one file plus the parser's significant-token view.
#[derive(Clone, Debug, Default)]
pub struct Tokens {
    /// Kind of each token.
    pub kind: Vec<TokenKind>,
    /// Start offset of each token, plus a final sentinel equal to the input length.
    pub start: Vec<u32>,
    /// Token indices of significant tokens.
    pub sig: Vec<u32>,
    /// Kind of each significant token.
    pub sig_kind: Vec<TokenKind>,
    /// Elm column of each significant token; bit 31 marks the first on its line.
    pub sig_col: Vec<u32>,
    /// Byte ranges where a `\r` advances the Elm column: comments and single-line string and
    /// char literals (`Parse/Space.hs:170,234`, `Parse/String.hs:213`). Elsewhere (whitespace,
    /// multi-line strings) it does not. Sorted and disjoint; feeds [`nuni_base::LineIndex`].
    pub cr_ranges: Vec<(u32, u32)>,
}

/// Bit 31 of `sig_col`: first significant token on its line.
pub const LINE_START: u32 = 1 << 31;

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

const fn op_char(b: u8) -> bool {
    matches!(
        b,
        b'+' | b'-'
            | b'/'
            | b'*'
            | b'='
            | b'.'
            | b'<'
            | b'>'
            | b':'
            | b'&'
            | b'|'
            | b'^'
            | b'?'
            | b'%'
            | b'!'
    )
}

const fn ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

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
        b"alias" => KwAlias,
        b"port" => KwPort,
        b"where" => KwWhere,
        b"infix" => KwInfix,
        b"effect" => KwEffect,
        _ => return None,
    })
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
    /// Whether a significant token was already seen on the current line.
    seen_sig_on_line: bool,
    /// The byte offset up to which the current line's column was last measured, and the
    /// column there: columns are computed incrementally, so each line is scanned once.
    col_at: usize,
    col_val: u32,
}

impl<'s> Lexer<'s> {
    fn push(&mut self, kind: TokenKind, start: usize) {
        self.out.kind.push(kind);
        self.out.start.push(start as u32);
    }

    fn diag(&mut self, code: nuni_base::DiagCode, start: usize, end: usize, msg: &str) {
        self.diags.push(Diagnostic::error(
            Phase::Syntax,
            code,
            Span::new(self.file, start as u32, end as u32),
            msg,
        ));
    }

    /// The Elm column of `at`, which is on the current line.
    fn elm_col(&mut self, at: usize) -> u32 {
        if self.col_at < self.line_start {
            self.col_at = self.line_start;
            self.col_val = 1;
        }
        let mut col = self.col_val;
        let mut i = self.col_at;
        let comments = &self.out.cr_ranges;
        // Ranges where `\r` counts, from here on.
        let mut c = comments.partition_point(|&(_, e)| (e as usize) <= i);
        while i < at {
            let b = self.src[i];
            while c < comments.len() && (comments[c].1 as usize) <= i {
                c += 1;
            }
            let in_comment = c < comments.len() && (comments[c].0 as usize) <= i;
            let starts_char = b & 0b1100_0000 != 0b1000_0000;
            if starts_char && !(b == b'\r' && !in_comment) {
                col += 1;
            }
            i += 1;
        }
        self.col_at = at;
        self.col_val = col;
        col
    }

    fn significant(&mut self, kind: TokenKind, start: usize) {
        let idx = self.out.kind.len() as u32 - 1;
        let mut col = self.elm_col(start);
        if !self.seen_sig_on_line {
            col |= LINE_START;
            self.seen_sig_on_line = true;
        }
        self.out.sig.push(idx);
        self.out.sig_kind.push(kind);
        self.out.sig_col.push(col);
    }

    fn name(&mut self, start: usize, end: usize) {
        let idx = self.out.kind.len() as u32 - 1;
        let s = std::str::from_utf8(&self.src[start..end]).expect("names are ASCII");
        let (qual, name) = match s.rfind('.') {
            Some(dot) => (self.names.intern(&s[..dot]).as_u32(), self.names.intern(&s[dot + 1..])),
            None => (NO_QUALIFIER, self.names.intern(s)),
        };
        self.name_syms.tokens.push(idx);
        self.name_syms.syms.push((qual, LocalSym::as_u32(name)));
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
                    self.line_start = i;
                    self.seen_sig_on_line = false;
                }
                b' ' | b'\r' => {
                    while i < n && (src[i] == b' ' || src[i] == b'\r') {
                        i += 1;
                    }
                    self.push(TokenKind::Whitespace, start);
                }
                b'\t' => {
                    while i < n && src[i] == b'\t' {
                        i += 1;
                    }
                    self.push(TokenKind::Tab, start);
                    self.diag(codes::TAB, start, i, "tab characters are not allowed; use spaces");
                }
                b'-' if src.get(i + 1) == Some(&b'-') => {
                    while i < n && src[i] != b'\n' {
                        i += 1;
                    }
                    self.push(TokenKind::LineComment, start);
                    self.out.cr_ranges.push((start as u32, i as u32));
                }
                b'{' if src.get(i + 1) == Some(&b'-') => {
                    let doc = src.get(i + 2) == Some(&b'|');
                    i += 2;
                    let mut depth = 1u32;
                    let mut tabs: Option<usize> = None;
                    while i < n && depth > 0 {
                        if src[i] == b'{' && src.get(i + 1) == Some(&b'-') {
                            depth += 1;
                            i += 2;
                        } else if src[i] == b'-' && src.get(i + 1) == Some(&b'}') {
                            depth -= 1;
                            i += 2;
                        } else {
                            // Elm rejects tabs inside block and doc comments (`MultiTab`,
                            // `Parse/Space.hs:221`); report each run of tabs once.
                            if src[i] == b'\t' && tabs.is_none() {
                                tabs = Some(i);
                            } else if src[i] != b'\t'
                                && let Some(t) = tabs.take()
                            {
                                self.diag(
                                    codes::TAB,
                                    t,
                                    i,
                                    "tab characters are not allowed; use spaces",
                                );
                            }
                            i += 1;
                        }
                    }
                    if let Some(t) = tabs {
                        self.diag(codes::TAB, t, i, "tab characters are not allowed; use spaces");
                    }
                    self.push(
                        if doc { TokenKind::DocComment } else { TokenKind::BlockComment },
                        start,
                    );
                    self.out.cr_ranges.push((start as u32, i as u32));
                    if depth > 0 {
                        self.diag(
                            codes::UNTERMINATED_COMMENT,
                            start,
                            i,
                            "this block comment is never closed with -}",
                        );
                    }
                    // A newline inside the comment starts a new line for layout purposes.
                    if let Some(nl) = src[start..i].iter().rposition(|&c| c == b'\n') {
                        self.line_start = start + nl + 1;
                        self.seen_sig_on_line = false;
                    }
                }
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    while i < n && ident_char(src[i]) {
                        i += 1;
                    }
                    let mut kind = if b.is_ascii_uppercase() {
                        TokenKind::UpperName
                    } else if &src[start..i] == b"_" {
                        TokenKind::Underscore
                    } else if let Some(k) = keyword(&src[start..i]) {
                        k
                    } else {
                        TokenKind::LowerName
                    };
                    // `A.B.c` / `A.B.C`: qualified names continue after an uppercase segment.
                    if kind == TokenKind::UpperName {
                        while i + 1 < n
                            && src[i] == b'.'
                            && (src[i + 1].is_ascii_alphabetic() || src[i + 1] == b'_')
                        {
                            let seg = i + 1;
                            let mut j = seg;
                            while j < n && ident_char(src[j]) {
                                j += 1;
                            }
                            let upper = src[seg].is_ascii_uppercase();
                            if !upper && keyword(&src[seg..j]).is_some() {
                                break;
                            }
                            i = j;
                            kind = if upper { TokenKind::QualUpper } else { TokenKind::QualLower };
                            if !upper {
                                break;
                            }
                        }
                    }
                    self.push(kind, start);
                    self.significant(kind, start);
                    if kind.is_name() {
                        self.name(start, i);
                    }
                }
                b'0'..=b'9' => {
                    let kind = self.number(&mut i);
                    self.push(kind, start);
                    self.significant(kind, start);
                }
                b'"' => {
                    let multi = src.get(i + 1) == Some(&b'"') && src.get(i + 2) == Some(&b'"');
                    let kind = if multi { TokenKind::MultiString } else { TokenKind::String };
                    let closed =
                        if multi { self.multi_string(&mut i) } else { self.quoted(&mut i, b'"') };
                    self.push(kind, start);
                    self.significant(kind, start);
                    if !multi {
                        self.out.cr_ranges.push((start as u32, i as u32));
                    }
                    if !closed {
                        self.diag(
                            codes::UNTERMINATED_LITERAL,
                            start,
                            i,
                            "this string is never closed",
                        );
                    }
                    if multi && let Some(nl) = src[start..i].iter().rposition(|&c| c == b'\n') {
                        self.line_start = start + nl + 1;
                        self.seen_sig_on_line = true;
                    }
                }
                b'\'' => {
                    let closed = self.quoted(&mut i, b'\'');
                    self.push(TokenKind::Char, start);
                    self.significant(TokenKind::Char, start);
                    self.out.cr_ranges.push((start as u32, i as u32));
                    if !closed {
                        self.diag(
                            codes::UNTERMINATED_LITERAL,
                            start,
                            i,
                            "this character literal is never closed",
                        );
                    }
                }
                _ if op_char(b) => {
                    while i < n
                        && op_char(src[i])
                        && !(src[i] == b'-' && src.get(i + 1) == Some(&b'-') && i > start)
                    {
                        i += 1;
                    }
                    let kind = match &src[start..i] {
                        b"=" => TokenKind::Equals,
                        b"->" => TokenKind::Arrow,
                        b":" => TokenKind::Colon,
                        b"|" => TokenKind::Bar,
                        b"." => TokenKind::Dot,
                        b".." => TokenKind::DotDot,
                        _ => TokenKind::Operator,
                    };
                    self.push(kind, start);
                    self.significant(kind, start);
                }
                b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b'\\' => {
                    i += 1;
                    let kind = match b {
                        b'(' => TokenKind::LParen,
                        b')' => TokenKind::RParen,
                        b'[' => TokenKind::LBracket,
                        b']' => TokenKind::RBracket,
                        b'{' => TokenKind::LBrace,
                        b'}' => TokenKind::RBrace,
                        b',' => TokenKind::Comma,
                        _ => TokenKind::Backslash,
                    };
                    self.push(kind, start);
                    self.significant(kind, start);
                }
                _ => {
                    // One invalid character: a UTF-8 sequence or a single stray byte.
                    i += 1;
                    while i < n && src[i] & 0b1100_0000 == 0b1000_0000 && i - start < 4 {
                        i += 1;
                    }
                    self.push(TokenKind::Invalid, start);
                    self.significant(TokenKind::Invalid, start);
                    self.diag(
                        codes::INVALID_CHARACTER,
                        start,
                        i,
                        "this character cannot appear here",
                    );
                }
            }
        }
        self.out.start.push(n as u32);
    }

    /// Lexes a number at `*i`. Elm: decimal digits, an optional fraction and exponent, or
    /// `0x` hex digits (`Parse/Number.hs`).
    fn number(&mut self, i: &mut usize) -> TokenKind {
        let src = self.src;
        let n = src.len();
        if src[*i] == b'0' && src.get(*i + 1) == Some(&b'x') {
            *i += 2;
            while *i < n && src[*i].is_ascii_hexdigit() {
                *i += 1;
            }
            return TokenKind::Int;
        }
        while *i < n && src[*i].is_ascii_digit() {
            *i += 1;
        }
        let mut kind = TokenKind::Int;
        if *i + 1 < n && src[*i] == b'.' && src[*i + 1].is_ascii_digit() {
            *i += 1;
            while *i < n && src[*i].is_ascii_digit() {
                *i += 1;
            }
            kind = TokenKind::Float;
        }
        if *i < n && (src[*i] == b'e' || src[*i] == b'E') {
            let mut j = *i + 1;
            if j < n && (src[j] == b'+' || src[j] == b'-') {
                j += 1;
            }
            if j < n && src[j].is_ascii_digit() {
                while j < n && src[j].is_ascii_digit() {
                    j += 1;
                }
                *i = j;
                kind = TokenKind::Float;
            }
        }
        kind
    }

    /// Lexes a `quote`-delimited literal on one line, with `\` escapes. Returns whether it
    /// was closed; an unclosed literal stops before the newline.
    fn quoted(&mut self, i: &mut usize, quote: u8) -> bool {
        let src = self.src;
        *i += 1;
        while *i < src.len() {
            match src[*i] {
                b'\\' => *i = (*i + 2).min(src.len()),
                b'\n' => return false,
                c if c == quote => {
                    *i += 1;
                    return true;
                }
                _ => *i += 1,
            }
        }
        false
    }

    /// Lexes a `"""…"""` literal. Returns whether it was closed.
    fn multi_string(&mut self, i: &mut usize) -> bool {
        let src = self.src;
        *i += 3;
        while *i < src.len() {
            if src[*i] == b'\\' {
                *i = (*i + 2).min(src.len());
            } else if src[*i..].starts_with(b"\"\"\"") {
                *i += 3;
                return true;
            } else {
                *i += 1;
            }
        }
        false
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
        seen_sig_on_line: false,
        col_at: 0,
        col_val: 1,
    };
    lx.run();
    debug_assert_eq!(lx.out.verify(bytes.len() as u32), Ok(()));
    Lexed { tokens: lx.out, names: lx.names, name_syms: lx.name_syms, diagnostics: lx.diags }
}
