//! The parser: significant tokens to a postorder CST, with recovery.
//!
//! Recursive descent over the significant-token view of [`Tokens`], following elm 0.19.1's
//! `Parse/*.hs` (read as a spec, never translated):
//!
//! - [`module`]: the header, imports, infix declarations and declarations (`Parse/Module.hs`,
//!   `Parse/Declaration.hs`), including every Syntax-phase rule there: annotation and definition
//!   pairing, doc comment slots, and where effect modules are allowed;
//! - [`types`] (`Parse/Type.hs`) and [`patterns`] (`Parse/Pattern.hs`);
//! - [`expr`]: expressions, with `case` and `let` layout (`Parse/Expression.hs`).
//!
//! **Layout.** A top-level declaration starts at column 1, and every other token of it is past
//! the indent and past column 1 (`Parse/Space.hs` `checkFreshLine`, `checkIndent`). A token at
//! column 1 therefore ends the current declaration; it is also the recovery point: tokens of
//! a declaration that do not parse are wrapped in an [`SyntaxKind::Error`] node up to there,
//! and the next declaration parses normally.
//!
//! **Operator characters** are one token each; the parser groups byte-adjacent ones
//! ([`Parser::at_word`]), as Elm's `word1`/`word2` and `chompOps` do by context.
//!
//! **Depth (I5).** A CST deeper than [`MAX_DEPTH`] gives a `Limit` diagnostic. Two mechanisms
//! enforce it. While parsing, a counter of nested expressions, patterns, types, parameters and
//! field accesses stops descending past [`MAX_DEPTH`]: every recursion of the parser, and the
//! one iterative wrap (`r.a.b`), passes through one of them, so the stack and the tree stay
//! bounded (each counted level adds at most a few wrapper nodes: `EBinOps`, `ECall`, `ENegate`).
//! After parsing, the exact height of each top-level item is measured in one pass over the
//! postorder array, and an item that makes the tree deeper than [`MAX_DEPTH`] gets `Limit`.

mod expr;
mod module;
mod patterns;
mod types;

use nuni_base::{DiagCode, Diagnostic, FileId, LocalInterner, LocalSym, Phase, Span, codes};

use crate::ast::Syntax;
use crate::cst::{Node, NodeId, SyntaxKind, SyntaxTree};
use crate::lex::{COL_MASK, Lexed, NO_QUALIFIER, POS_ADJACENT, TokenKind, Tokens};
use crate::messages::{self, Message};

/// The deepest syntactic nesting the parser accepts (architecture I5).
pub const MAX_DEPTH: u32 = 512;

/// What the parser must know about the module's package (`Parse/Module.hs` `ProjectType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ParseOptions {
    /// A kernel package (author `elm` or `elm-explorations`): infix declarations and effect
    /// modules are allowed.
    pub kernel: bool,
}

/// Words that are keywords only in position; they lex as lower names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctx {
    Alias,
    Infix,
    Left,
    Right,
    Non,
    Effect,
    Port,
    Command,
    Subscription,
    Module,
    Exposing,
    Import,
    As,
    Type,
    Where,
    Class,
    Instance,
    Deriving,
}

const CTX_WORDS: [&str; 18] = [
    "alias",
    "infix",
    "left",
    "right",
    "non",
    "effect",
    "port",
    "command",
    "subscription",
    "module",
    "exposing",
    "import",
    "as",
    "type",
    "where",
    "class",
    "instance",
    "deriving",
];

impl Ctx {
    /// The kind a token has where it is this word, which most have.
    fn kind(self) -> TokenKind {
        match self {
            Ctx::Module => TokenKind::KwModule,
            Ctx::Exposing => TokenKind::KwExposing,
            Ctx::Import => TokenKind::KwImport,
            Ctx::As => TokenKind::KwAs,
            Ctx::Type => TokenKind::KwType,
            Ctx::Where => TokenKind::KwWhere,
            Ctx::Class => TokenKind::KwClass,
            Ctx::Instance => TokenKind::KwInstance,
            Ctx::Deriving => TokenKind::KwDeriving,
            _ => TokenKind::LowerName,
        }
    }
}

/// The text of a word that expressions are built with, which can be the name of a field.
fn expression_word(kind: Option<TokenKind>) -> Option<&'static str> {
    use TokenKind::*;
    Some(match kind? {
        KwLet => "let",
        KwIn => "in",
        KwIf => "if",
        KwThen => "then",
        KwElse => "else",
        KwCase => "case",
        KwOf => "of",
        KwDo => "do",
        _ => return None,
    })
}

struct Parser<'t> {
    toks: &'t Tokens,
    file: FileId,
    opts: ParseOptions,
    pos: usize,
    nodes: Vec<Node>,
    diags: Vec<Diagnostic>,
    depth: u32,
    /// Whether the current declaration already reported an error.
    decl_errored: bool,
    /// The node count when the current top-level item began.
    item_nodes: usize,
    /// Every error the parser met, reported or not (an item reports its first): a node begun
    /// and finished with none between was built on the clean path and matches strictly; one
    /// with some, and a `Missing` node, get [`Node::IN_ERRORED`] as they are finished.
    errors: u32,
    /// Whether the nesting limit fired in the current declaration.
    limited: bool,
    /// The local name symbol of each significant token, or [`NO_SYM`].
    sig_sym: Vec<u32>,
    /// The local symbols of [`CTX_WORDS`].
    ctx_syms: [u32; 18],
    /// Where the header says `effect module`, if it does.
    manager: Option<Span>,
    /// The layout indent: a token continues a construct when its column is greater
    /// (`Parse/Primitives.hs` state `_indent`); 0 at the top level.
    indent: u32,
    /// The local symbol of the operator `-`, or [`NO_SYM`].
    minus_sym: u32,
    /// The significant index of the first token of a `case` branch or `let` definition: it
    /// sits at the indent (its alignment was checked), so it is exempt from the indent check.
    first_ok: Option<usize>,
    /// The column of the innermost `do`'s lines ([`Parser::continues_do_line`]).
    do_column: Option<u32>,
    /// The tokens that their place makes another kind than the lexer did, in order.
    placed: Vec<(u32, TokenKind)>,
}

/// No name at this significant token.
const NO_SYM: u32 = u32::MAX;

/// A qualified name (`A.b`): named, so not a punctuation run, but equal to no unqualified name
/// (`sym_at` is compared with the local symbols of words, of `-` and of annotated names).
const QUALIFIED: u32 = NO_SYM - 1;

/// Where a node started: the node count and its first token.
#[derive(Clone, Copy)]
struct Mark {
    nodes: usize,
    first: u32,
    /// [`Parser::errors`] when the node began.
    errors: u32,
}

/// `->`.
const ARROW: &[TokenKind] = &[TokenKind::Minus, TokenKind::Gt];
/// `<-`.
const BIND: &[TokenKind] = &[TokenKind::Lt, TokenKind::Minus];
/// `..`.
const DOT_DOT: &[TokenKind] = &[TokenKind::Dot, TokenKind::Dot];
/// `::`.
const CONS: &[TokenKind] = &[TokenKind::Colon, TokenKind::Colon];
/// `=>`, after a context.
const FAT_ARROW: &[TokenKind] = &[TokenKind::Equals, TokenKind::Gt];

impl<'t> Parser<'t> {
    fn n_sig(&self) -> usize {
        self.toks.sig.len()
    }

    fn at_end(&self) -> bool {
        self.pos >= self.n_sig()
    }

    fn peek(&self) -> Option<TokenKind> {
        self.toks.sig_kind.get(self.pos).copied()
    }

    fn peek_at(&self, k: usize) -> Option<TokenKind> {
        self.toks.sig_kind.get(self.pos + k).copied()
    }

    /// The Elm column of the significant token at `self.pos + k`.
    fn col_at(&self, k: usize) -> Option<u32> {
        self.toks.sig_col.get(self.pos + k).map(|&c| c & COL_MASK)
    }

    /// Whether the current token starts a new top-level item: it is at column 1 (Elm's
    /// `checkFreshLine`) or the file ended.
    fn at_boundary(&self) -> bool {
        self.col_at(0).is_none_or(|c| c == 1)
    }

    /// Whether the current token continues the current construct: Elm's `checkIndent`, a
    /// column past the indent and past 1.
    fn continues(&self) -> bool {
        self.continues_at(0)
    }

    /// Whether the token at `self.pos + k` continues the current construct.
    fn continues_at(&self, k: usize) -> bool {
        let first = self.first_ok == Some(self.pos + k);
        self.col_at(k).is_some_and(|c| (first || c > self.indent) && c > 1)
            || self.continues_do_line(k)
    }

    /// Whether the token at `self.pos + k` stands where the lines of the innermost `do` start
    /// and is one that no line starts with, so it continues the line before it.
    fn continues_do_line(&self, k: usize) -> bool {
        self.do_column == Some(self.indent)
            && self.col_at(k) == Some(self.indent)
            && matches!(
                self.peek_at(k),
                Some(
                    TokenKind::KwThen
                        | TokenKind::KwElse
                        | TokenKind::KwOf
                        | TokenKind::KwIn
                        | TokenKind::Comma
                        | TokenKind::RParen
                        | TokenKind::RBracket
                        | TokenKind::RBrace
                )
            )
    }

    /// Whether the current token is an upper name, qualified or not, that continues the
    /// current construct.
    fn at_upper(&self) -> bool {
        matches!(self.peek(), Some(TokenKind::UpperName | TokenKind::QualUpper)) && self.continues()
    }

    /// Whether the current token is aligned with the block (Elm's `checkAligned`).
    fn aligned(&self) -> bool {
        self.col_at(0) == Some(self.indent)
    }

    /// Whether the token at `self.pos + k` starts at Elm's end position of the token before
    /// it (only `\r`s between): the lexer's position bit.
    fn pos_adjacent(&self, k: usize) -> bool {
        self.toks.sig_col.get(self.pos + k).is_some_and(|&c| c & POS_ADJACENT != 0)
    }

    /// Whether the token at `self.pos + k` directly follows the one before it (no trivia).
    fn adjacent(&self, k: usize) -> bool {
        let at = self.pos + k;
        at > 0 && at < self.n_sig() && self.toks.sig[at - 1] + 1 == self.toks.sig[at]
    }

    /// Whether the current token is the contextual keyword `w`.
    fn at_ctx(&self, w: Ctx) -> bool {
        self.at_ctx_at(0, w)
    }

    fn at_ctx_at(&self, k: usize, w: Ctx) -> bool {
        self.peek_at(k) == Some(TokenKind::LowerName)
            && self.sig_sym[self.pos + k] == self.ctx_syms[w as usize]
    }

    /// Whether a declaration starts here with the word `w`, and not one of a value of that name:
    /// `type = …` or `type : …`.
    fn at_declaration(&self, w: Ctx) -> bool {
        self.at_ctx(w) && !matches!(self.peek_at(1), Some(TokenKind::Equals | TokenKind::Colon))
    }

    /// Consumes the current token, whose place makes it a `kind`.
    fn bump_as(&mut self, kind: TokenKind) {
        if self.peek() != Some(kind) {
            self.placed.push((self.toks.sig[self.pos], kind));
        }
        self.bump();
    }

    /// Consumes the word `w` if it is next and continues the declaration.
    fn eat_ctx(&mut self, w: Ctx) -> bool {
        let next = self.at_ctx(w) && self.continues();
        if next {
            self.bump_as(w.kind());
        }
        next
    }

    /// Requires the word `w` next, in the current declaration.
    fn expect_ctx(&mut self, w: Ctx, msg: Message) -> bool {
        self.eat_ctx(w) || self.absent(msg)
    }

    /// Whether the token at `self.pos + k` can be the name of a field, by kind only.
    fn names_field(&self, k: usize) -> bool {
        let kind = self.peek_at(k);
        kind == Some(TokenKind::LowerName) || expression_word(kind).is_some()
    }

    /// The name symbol of the significant token at `self.pos + k`.
    fn sym_at(&self, k: usize) -> u32 {
        self.sig_sym.get(self.pos + k).copied().unwrap_or(NO_SYM)
    }

    /// The token index just after the last consumed significant token.
    fn after_prev(&self) -> u32 {
        if self.pos == 0 { 0 } else { self.toks.sig[self.pos - 1] + 1 }
    }

    fn mark(&self) -> Mark {
        Mark { nodes: self.nodes.len(), first: self.after_prev(), errors: self.errors }
    }

    /// Closes a node of `kind` begun at `m`: it holds the nodes and tokens since.
    fn finish(&mut self, kind: SyntaxKind, m: Mark) {
        let end = self.after_prev().max(m.first);
        let flags = if self.errors == m.errors { 0 } else { Node::IN_ERRORED };
        self.push_node(kind, flags, m.first, end, self.nodes.len() - m.nodes + 1);
    }

    /// An empty `Missing` node where something required is absent.
    fn missing(&mut self) {
        let at = self.after_prev();
        self.push_node(SyntaxKind::Missing, Node::IN_ERRORED, at, at, 1);
    }

    fn push_node(
        &mut self,
        kind: SyntaxKind,
        flags: u16,
        first: u32,
        end: u32,
        subtree_size: usize,
    ) {
        let subtree_size = subtree_size as u32;
        self.nodes.push(Node { kind, flags, first_token: first, end_token: end, subtree_size });
    }

    fn bump(&mut self) {
        self.pos += 1;
    }

    fn bump_n(&mut self, n: usize) {
        self.pos += n;
    }

    /// Consumes every token up to the next top-level item.
    fn bump_to_boundary(&mut self) {
        while !self.at_boundary() {
            self.bump();
        }
    }

    /// Whether the significant tokens at `self.pos + k` match `word`, each byte-adjacent to
    /// the one before (Elm's `word2`: a punctuation word made of operator characters, such as
    /// `->` or `..`).
    fn at_word(&self, k: usize, word: &[TokenKind]) -> bool {
        word.iter()
            .enumerate()
            .all(|(j, &kind)| self.peek_at(k + j) == Some(kind) && (j == 0 || self.adjacent(k + j)))
    }

    /// Consumes the punctuation word `word` if it is next and continues the declaration.
    fn eat_word(&mut self, word: &[TokenKind]) -> bool {
        if self.at_word(0, word) && self.continues() {
            self.bump_n(word.len());
            true
        } else {
            false
        }
    }

    fn eat(&mut self, k: TokenKind) -> bool {
        if self.peek() == Some(k) && self.continues() {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Parses `one` while `starts` holds at a token that continues the current construct. It
    /// stops when `one` consumes nothing (the nesting limit fired), so it always ends.
    fn repeat(&mut self, starts: fn(&Self) -> bool, one: fn(&mut Self)) {
        while self.continues() && starts(self) {
            let before = self.pos;
            one(self);
            if self.pos == before {
                break;
            }
        }
    }

    /// Parses `one` as one level of nesting (I5): past [`MAX_DEPTH`], a `Missing` instead.
    fn nested(&mut self, one: fn(&mut Self)) {
        if self.enter() {
            one(self);
        } else {
            self.missing();
        }
        self.leave();
    }

    /// `one ("," one)*`: returns how many.
    fn comma_list(&mut self, one: fn(&mut Self)) -> usize {
        one(self);
        let mut n = 1;
        while self.eat(TokenKind::Comma) {
            one(self);
            n += 1;
        }
        n
    }

    /// `[` (items `one`) `]`, the `[` next.
    fn list(&mut self, one: fn(&mut Self), unclosed: Message) {
        self.bump(); // [
        if !self.eat(TokenKind::RBracket) {
            self.comma_list(one);
            self.expect(TokenKind::RBracket, unclosed);
        }
    }

    /// After `(`, not unit: `one` alone is a `paren`, several are a `tuple`. Returns which.
    fn parenthesized(
        &mut self,
        one: fn(&mut Self),
        paren: SyntaxKind,
        tuple: SyntaxKind,
    ) -> SyntaxKind {
        let n = self.comma_list(one);
        self.expect(TokenKind::RParen, messages::UNCLOSED_PAREN);
        if n == 1 { paren } else { tuple }
    }

    /// The items `one` of a block (`layout.block`: a `case`, a `let`, a `where` body),
    /// `empty` reported when none continues the construct. The first item's column becomes
    /// the indent; the first token of each item sits there, its alignment checked, so it is
    /// exempt from the indent check ([`Parser::first_ok`]). An aligned token starts another
    /// item only if `starts` holds there; otherwise, an aligned `)` or `in` say, the block
    /// ends.
    fn aligned_block(&mut self, one: fn(&mut Self), starts: fn(&Self) -> bool, empty: Message) {
        if !self.continues() {
            self.error(codes::PARSE_ERROR, empty);
            self.missing();
            return;
        }
        let outer = self.indent;
        self.indent = self.col_at(0).expect("a token");
        loop {
            let before = self.pos;
            self.first_ok = Some(self.pos);
            one(self);
            if self.pos == before || !self.aligned() || !starts(self) {
                break;
            }
        }
        self.first_ok = None;
        self.indent = outer;
    }

    /// `Upper term*` or a term (types' `app`, patterns' `exprPart`): a head name with its
    /// arguments is a `kind` node.
    fn applied(&mut self, starts: fn(&Self) -> bool, term: fn(&mut Self), kind: SyntaxKind) {
        if self.at_upper() {
            let m = self.mark();
            self.bump();
            self.repeat(starts, term);
            self.finish(kind, m);
        } else {
            term(self);
        }
    }

    /// `one (word one)*`, one flat `kind` node begun at `m` when there is a `word` (`->` in
    /// types, `::` in patterns).
    fn joined(&mut self, m: Mark, word: &[TokenKind], one: fn(&mut Self), kind: SyntaxKind) {
        one(self);
        let mut joins = 0;
        while self.eat_word(word) {
            one(self);
            joins += 1;
        }
        if joins > 0 {
            self.finish(kind, m);
        }
    }

    /// After `{` of a record or record type: `}`, or `[base |] field, … }` where a field is
    /// `name sep value`, a `field` node. Returns whether there is a base (an update or an
    /// extensible record type).
    fn record_fields(
        &mut self,
        (sep, sep_msg): (TokenKind, Message),
        value: fn(&mut Self),
        field: SyntaxKind,
        close_msg: Message,
    ) -> bool {
        if self.eat(TokenKind::RBrace) {
            return false;
        }
        // `{ r | … }`: the base and `|` are the record's own tokens.
        let base = self.peek() == Some(TokenKind::LowerName)
            && self.continues()
            && self.peek_at(1) == Some(TokenKind::Bar)
            && self.continues_at(1);
        if base {
            self.bump_n(2);
        }
        loop {
            let f = self.mark();
            // `{ if = 1 }`: a word followed by the separator can only be a name.
            let named = if self.names_field(0) && self.peek_at(1) == Some(sep) && self.continues() {
                self.bump_as(TokenKind::LowerName);
                true
            } else {
                self.expect(TokenKind::LowerName, messages::MISSING_FIELD_NAME)
            };
            if named && self.expect(sep, sep_msg) {
                value(self);
            }
            self.finish(field, f);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, close_msg);
        base
    }

    /// Requires the punctuation word `word` next, in the current declaration.
    #[inline]
    fn expect_word(&mut self, word: &[TokenKind], msg: Message) -> bool {
        self.eat_word(word) || self.absent(msg)
    }

    /// Requires `k` next, in the current declaration.
    #[inline]
    fn expect(&mut self, k: TokenKind, msg: Message) -> bool {
        self.eat(k) || self.absent(msg)
    }

    /// A required token is absent: reports `msg` and puts a `Missing` (recovery, so cold).
    #[cold]
    fn absent(&mut self, msg: Message) -> bool {
        self.error(codes::PARSE_ERROR, msg);
        self.missing();
        false
    }

    /// The number of byte-adjacent operator-character tokens from `self.pos + k`.
    fn op_run(&self, k: usize) -> usize {
        let mut n = 0;
        while self.peek_at(k + n).is_some_and(TokenKind::is_op_char)
            && (n == 0 || self.adjacent(k + n))
        {
            n += 1;
        }
        n
    }

    /// Whether the run at `self.pos + k` is punctuation, not an operator (`=`, `|`, `->`,
    /// `:`, `.`, `..`; `Parse/Symbol.hs` `operator`). The lexer names no such run.
    fn reserved_run(&self, k: usize) -> bool {
        self.sym_at(k) == NO_SYM
    }

    /// The operator of an operator reference, after its `(`: a run at `self.pos + k` closed
    /// by an adjacent `)` (Elm's `Symbol.operator`, then `word1 ')'`), and not reserved; `..`
    /// is the exception, an operator to Elm, which reserves only `.`, `|`, `->`, `=` and `:`.
    /// Returns its length.
    fn closed_operator(&self, k: usize) -> Option<usize> {
        let n = self.op_run(k);
        let closed =
            n > 0 && self.peek_at(k + n) == Some(TokenKind::RParen) && self.adjacent(k + n);
        let dot_dot = n == 2 && self.peek_at(k) == Some(TokenKind::Dot);
        (closed && (dot_dot || !self.reserved_run(k))).then_some(n)
    }

    /// Whether the next tokens are an operator in parentheses, `(op)`, all adjacent (Elm:
    /// `word1 '('`, [`Parser::closed_operator`]). Returns the number of operator characters.
    fn paren_operator(&self) -> Option<usize> {
        if self.peek() != Some(TokenKind::LParen) || !self.continues() || !self.adjacent(1) {
            return None;
        }
        self.closed_operator(1)
    }

    /// The span of significant token `at`, if there is one.
    fn span_of(&self, at: usize) -> Option<Span> {
        let (s, e) = self.toks.range(*self.toks.sig.get(at)?);
        Some(Span::new(self.file, s, e))
    }

    /// The current token's span, or an empty one at the end of the file.
    fn span_of_current(&self) -> Span {
        self.span_of(self.pos).unwrap_or_else(|| {
            let end = *self.toks.start.last().unwrap_or(&0);
            Span::new(self.file, end, end)
        })
    }

    /// Reports an error at the current token: the item's first one is its diagnostic.
    fn error(&mut self, code: DiagCode, msg: Message) {
        self.error_at(code, self.pos, msg);
    }

    /// Reports an error at significant token `at` (the current one, or one already consumed).
    fn error_at(&mut self, code: DiagCode, at: usize, msg: Message) {
        self.errors += 1;
        if !self.decl_errored {
            self.decl_errored = true;
            let span = self.span_of(at).unwrap_or_else(|| self.span_of_current());
            // What starts a line of the file is the next declaration, and nothing for this one.
            let inside = msg == messages::MISSING_DECLARATION
                || self.toks.sig_col.get(at).is_some_and(|&c| c & COL_MASK > 1);
            let found = self.toks.sig.get(at).map(|&t| self.toks.kind[t as usize]).filter(|_| inside);
            let msg = found.and_then(|found| messages::instead(msg, found)).unwrap_or(msg);
            self.diags.push(Diagnostic::error(Phase::Syntax, code, span, msg.text()));
        }
    }

    /// Wraps every remaining token of the current declaration in an `Error` node.
    fn skip_to_boundary(&mut self) {
        if self.at_boundary() {
            return;
        }
        let m = self.mark();
        self.bump_to_boundary();
        self.finish(SyntaxKind::Error, m);
    }

    /// Enters one level of nesting; `false` (after one `Limit` diagnostic) beyond [`MAX_DEPTH`].
    fn enter(&mut self) -> bool {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.errors += 1;
            if !self.limited {
                self.limited = true;
                self.decl_errored = true;
                let span = self.span_of_current();
                self.diags.push(Diagnostic::limit(
                    Phase::Syntax,
                    codes::NESTING_LIMIT,
                    span,
                    messages::NESTED_TOO_DEEP.text(),
                ));
            }
            return false;
        }
        true
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    /// Starts a new top-level item: its errors are its own.
    fn begin_item(&mut self) {
        self.decl_errored = false;
        self.limited = false;
        self.item_nodes = self.nodes.len();
    }

    /// Ends a top-level item: anything left before the next column-1 token is an error. An
    /// item with an error has [`Node::ERRORED`] set on each of its top-level nodes.
    fn end_item(&mut self) {
        if !self.at_boundary() {
            let alias = self.at_ctx(Ctx::Deriving);
            self.error(
                codes::PARSE_ERROR,
                if alias { messages::DERIVING_ALIAS } else { messages::STUCK_IN_DECLARATION },
            );
            self.skip_to_boundary();
        }
        if self.decl_errored {
            // Postorder: the item's top-level nodes end at the last node, each preceded by
            // its subtree.
            let mut i = self.nodes.len();
            while i > self.item_nodes {
                let n = &mut self.nodes[i - 1];
                n.flags |= Node::ERRORED;
                i -= n.subtree_size as usize;
            }
        }
    }

    // ---- file structure ----

    fn file(&mut self) {
        // The header and every declaration start on a fresh line at column 1
        // (`Parse/Module.hs` `freshLine`); an indented first token is a syntax error.
        if !self.at_end() && !self.at_boundary() {
            self.begin_item();
            self.error(codes::DECLARATION_INDENTED, messages::DECLARATION_INDENTED);
            self.skip_to_boundary();
            self.end_item();
        }
        // `module` or `effect module`, or Elm's `port module`, to say that there is none.
        if self.at_declaration(Ctx::Module)
            || (self.at_ctx(Ctx::Effect) || self.at_ctx(Ctx::Port))
                && self.at_ctx_at(1, Ctx::Module)
                && self.continues_at(1)
        {
            self.begin_item();
            self.header();
            self.end_item();
        }
        while self.at_declaration(Ctx::Import) {
            self.begin_item();
            self.import();
            self.end_item();
        }
        // `chompInfixes` runs only in kernel packages, between the imports and the
        // declarations; elsewhere `infix …` parses as (and fails as) a value declaration.
        if self.opts.kernel {
            while self.at_ctx(Ctx::Infix) {
                self.begin_item();
                self.infix();
                self.end_item();
            }
        }
        // A module has at least one declaration (`chompDecls` parses one before looping).
        if self.at_end() && self.diags.is_empty() {
            self.begin_item();
            self.error(codes::PARSE_ERROR, messages::NO_DECLARATIONS);
        }
        while !self.at_end() {
            self.begin_item();
            self.decl();
            self.end_item();
        }
        // Checked after the whole module parsed: one with a syntax error is not told of this too.
        if let Some(header) = self.manager
            && !self.opts.kernel
            && !self.diags.iter().any(|d| d.phase == Phase::Syntax)
        {
            let (code, msg) = (codes::EFFECT_OUTSIDE_KERNEL, messages::EFFECT_MODULE_OUTSIDE_KERNEL);
            self.diags.push(Diagnostic::error(Phase::Syntax, code, header, msg.text()));
        }
        // Eof owns the trailing trivia.
        let n_tokens = self.toks.len() as u32;
        self.push_node(SyntaxKind::Eof, 0, self.after_prev(), n_tokens, 1);
        self.push_node(SyntaxKind::File, 0, 0, n_tokens, self.nodes.len() + 1);
    }
}

/// Parses a lexed file. Never fails: problems become diagnostics plus `Error`/`Missing`
/// nodes, and the tree always covers every token.
pub fn parse(
    lexed: Lexed<'_>,
    file: FileId,
    opts: ParseOptions,
) -> (SyntaxTree, LocalInterner<'_>) {
    let Lexed { mut tokens, mut names, mut name_syms, diagnostics } = lexed;
    // The name symbol of each significant token, by one merge of the two ascending lists.
    let mut sig_sym = vec![NO_SYM; tokens.sig.len()];
    let mut k = 0;
    for (n, &tok) in name_syms.tokens.iter().enumerate() {
        while k < tokens.sig.len() && tokens.sig[k] < tok {
            k += 1;
        }
        if k < tokens.sig.len() && tokens.sig[k] == tok {
            let (q, name) = name_syms.syms[n];
            sig_sym[k] = if q == NO_QUALIFIER { name } else { QUALIFIED };
        }
    }
    let ctx_syms = CTX_WORDS.map(|w| LocalSym::as_u32(names.intern(w)));
    let minus_sym = LocalSym::as_u32(names.intern("-"));
    let mut p = Parser {
        toks: &tokens,
        file,
        opts,
        pos: 0,
        nodes: Vec::new(),
        diags: Vec::new(),
        depth: 0,
        decl_errored: false,
        item_nodes: 0,
        errors: 0,
        limited: false,
        sig_sym,
        ctx_syms,
        manager: None,
        indent: 0,
        minus_sym,
        first_ok: None,
        do_column: None,
        placed: Vec::new(),
    };
    p.file();
    let Parser { nodes, diags, file, placed, .. } = p;
    for (token, kind) in placed {
        let was = std::mem::replace(&mut tokens.kind[token as usize], kind);
        // A field has a name, which the lexer gave none of these.
        if let Some(word) = expression_word(Some(was)) {
            let at = name_syms.tokens.partition_point(|&t| t < token);
            name_syms.tokens.insert(at, token);
            name_syms.syms.insert(at, (NO_QUALIFIER, LocalSym::as_u32(names.intern(word))));
        }
    }
    let lexical: Vec<u32> = diagnostics.iter().map(|d| d.primary.start).collect();
    let mut all = diagnostics;
    all.extend(diags);
    let mut tree = SyntaxTree::new(tokens, nodes, name_syms, all);
    // The lexer's errors are their items' too (their spans are exact, unlike a parser error
    // at an item boundary, which `end_item` attributes).
    flag_items_at(&mut tree, &lexical);
    limit_depth(&mut tree, file);
    debug_assert_eq!(tree.verify(), Ok(()));
    debug_assert_eq!(crate::shape::conforms(&tree), Ok(()));
    (tree, names)
}

/// Sets [`Node::ERRORED`] on each top-level node whose bytes hold one of `offsets` (sorted or
/// not; items are disjoint and in order).
fn flag_items_at(tree: &mut SyntaxTree, offsets: &[u32]) {
    if offsets.is_empty() {
        return;
    }
    let mut ranges: Vec<(u32, u32, NodeId)> = tree
        .children_rev(tree.root())
        .map(|c| {
            let n = tree.node(c);
            (tree.tokens.start[n.first_token as usize], tree.tokens.start[n.end_token as usize], c)
        })
        .collect();
    ranges.reverse();
    for &at in offsets {
        let i = ranges.partition_point(|&(s, _, _)| s <= at);
        if i > 0 && at < ranges[i - 1].1.max(ranges[i - 1].0 + 1) {
            flag_item(tree, ranges[i - 1].2);
        }
    }
}

/// Gives `Limit` to every top-level item that makes the tree deeper than [`MAX_DEPTH`] nodes
/// (the root counts), unless the parser already limited it. One pass: in postorder a node's
/// children precede it, so its height is known from theirs.
fn limit_depth(tree: &mut SyntaxTree, file: FileId) {
    let n = tree.nodes.len();
    let mut height = vec![0u32; n];
    for i in 0..n {
        let id = NodeId(i as u32);
        height[i] = tree.children_rev(id).map(|c| height[c.0 as usize]).max().unwrap_or(0) + 1;
    }
    let items: Vec<NodeId> = tree.children_rev(tree.root()).collect();
    for item in items.into_iter().rev() {
        if height[item.0 as usize] < MAX_DEPTH {
            continue;
        }
        let node = *tree.node(item);
        let (start, end) = (
            tree.tokens.start[node.first_token as usize],
            tree.tokens.start[node.end_token as usize],
        );
        let limited = tree.diagnostics.iter().any(|d| {
            d.kind == nuni_base::DiagKind::Limit
                && d.primary.start >= start
                && d.primary.start < end.max(start + 1)
        });
        if !limited {
            // Report it where the nesting is deepest: walk down through a child one level
            // shallower each step, to a leaf (its first significant token, if it has one).
            let mut deep = item;
            loop {
                let want = height[deep.0 as usize] - 1;
                match Syntax::new(tree, deep)
                    .children_rev()
                    .find(|c| height[c.0 as usize] == want && want > 0)
                {
                    Some(c) => deep = c,
                    None => break,
                }
            }
            let at = tree
                .first_significant(deep)
                .or_else(|| tree.first_significant(item))
                .map_or((start, start), |t| tree.tokens.range(t));
            tree.diagnostics.push(Diagnostic::limit(
                Phase::Syntax,
                codes::NESTING_LIMIT,
                Span::new(file, at.0, at.1),
                messages::NESTED_TOO_DEEP.text(),
            ));
        }
        flag_item(tree, item);
    }
}

/// Sets [`Node::ERRORED`] on a top-level item after parsing (a lexical error, the depth
/// limit). An item whose errors the parser met is flagged already and has
/// [`Node::IN_ERRORED`] on its recovered nodes only (the others, built on the clean path,
/// match strictly: `conforms`); one flagged here met no parser error to mark its nodes, so
/// it is lenient throughout.
fn flag_item(tree: &mut SyntaxTree, item: NodeId) {
    let node = &mut tree.nodes[item.0 as usize];
    if node.errored() {
        return;
    }
    node.flags |= Node::ERRORED;
    let first = item.0 + 1 - node.subtree_size;
    for n in &mut tree.nodes[first as usize..=item.0 as usize] {
        n.flags |= Node::IN_ERRORED;
    }
}
