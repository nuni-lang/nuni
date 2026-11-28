//! The parser: significant tokens to a postorder CST, with recovery.
//!
//! Recursive descent over the significant-token view of [`Tokens`], following elm 0.19.1's
//! `Parse/*.hs` (read as a spec, never translated):
//!
//! - [`module`]: the header, imports, infix declarations and declarations (`Parse/Module.hs`,
//!   `Parse/Declaration.hs`), including every Syntax-phase rule there: annotation and definition
//!   pairing, doc comment slots, and the `checkEffects` table for ports and effect modules;
//! - [`types`] (`Parse/Type.hs`) and [`patterns`] (`Parse/Pattern.hs`);
//! - [`expr`]: expressions, with `case` and `let` layout (`Parse/Expression.hs`).
//!
//! **Layout.** A top-level declaration starts at column 1, and every other token of it is past
//! the indent and past column 1 (`Parse/Space.hs` `checkFreshLine`, `checkIndent`), on Elm's
//! `Word16` columns, so a token 65,536 columns further also counts as column 1. A token at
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

use crate::cst::{Node, NodeId, SyntaxKind, SyntaxTree};
use crate::lex::{COL_MASK, Lexed, NO_QUALIFIER, POS_ADJACENT, TokenKind, Tokens};

/// The deepest syntactic nesting the parser accepts (architecture I5).
pub const MAX_DEPTH: u32 = 512;

/// What the parser must know about the module's package (`Parse/Module.hs` `ProjectType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ParseOptions {
    /// A kernel package (author `elm` or `elm-explorations`): infix declarations and effect
    /// modules are allowed.
    pub kernel: bool,
    /// A package rather than an application: port modules and ports are not allowed.
    pub package: bool,
}

/// Words that are keywords only in position (`Parse/Keyword.hs`); they lex as lower names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
enum Ctx {
    Alias,
    Infix,
    Left,
    Right,
    Non,
    Effect,
    Command,
    Subscription,
}

const CTX_WORDS: [&str; 8] =
    ["alias", "infix", "left", "right", "non", "effect", "command", "subscription"];

/// The module's effects, as the header declares them (`Parse/Module.hs` `Effects`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Effects {
    /// No header.
    Headerless,
    /// `module …`, with the header's span.
    Plain(Span),
    /// `port module …`.
    Ports(Span),
    /// `effect module …`.
    Manager(Span),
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
    /// Whether the nesting limit fired in the current declaration.
    limited: bool,
    /// The local name symbol of each significant token, or [`NO_SYM`].
    sig_sym: Vec<u32>,
    /// The local symbols of [`CTX_WORDS`].
    ctx_syms: [u32; 8],
    effects: Effects,
    /// The layout indent: a token continues a construct when its column is greater
    /// (`Parse/Primitives.hs` state `_indent`); 0 at the top level.
    indent: u16,
    /// The local symbol of the operator `-`, or [`NO_SYM`].
    minus_sym: u32,
    /// The significant index of the first token of a `case` branch or `let` definition: it
    /// sits at the indent (its alignment was checked), so it is exempt from the indent check.
    first_ok: Option<usize>,
    /// The span of the last port declaration's name, if any.
    last_port: Option<Span>,
}

/// No name at this significant token.
const NO_SYM: u32 = u32::MAX;

/// Where a node started: the node count and its first token.
#[derive(Clone, Copy)]
struct Mark {
    nodes: usize,
    first: u32,
}

/// `->`.
const ARROW: &[TokenKind] = &[TokenKind::Minus, TokenKind::Gt];
/// `..`.
const DOT_DOT: &[TokenKind] = &[TokenKind::Dot, TokenKind::Dot];
/// `::`.
const CONS: &[TokenKind] = &[TokenKind::Colon, TokenKind::Colon];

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

    /// The Elm column of the significant token at `self.pos + k` (Elm's `Word16`, wrapping).
    fn col_at(&self, k: usize) -> Option<u16> {
        self.toks.sig_col.get(self.pos + k).map(|&c| (c & COL_MASK) as u16)
    }

    /// Whether the current token starts a new top-level item: it is at column 1 (Elm's
    /// `checkFreshLine`, on its `Word16` column) or the file ended.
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

    /// The name symbol of the significant token at `self.pos + k`.
    fn sym_at(&self, k: usize) -> u32 {
        self.sig_sym.get(self.pos + k).copied().unwrap_or(NO_SYM)
    }

    /// The token index just after the last consumed significant token.
    fn after_prev(&self) -> u32 {
        if self.pos == 0 { 0 } else { self.toks.sig[self.pos - 1] + 1 }
    }

    fn mark(&self) -> Mark {
        Mark { nodes: self.nodes.len(), first: self.after_prev() }
    }

    fn finish(&mut self, kind: SyntaxKind, m: Mark) {
        let end = self.after_prev().max(m.first);
        let subtree_size = (self.nodes.len() - m.nodes + 1) as u32;
        self.nodes.push(Node {
            kind,
            flags: 0,
            first_token: m.first,
            end_token: end,
            subtree_size,
        });
    }

    fn missing(&mut self) {
        let at = self.after_prev();
        self.nodes.push(Node {
            kind: SyntaxKind::Missing,
            flags: 0,
            first_token: at,
            end_token: at,
            subtree_size: 1,
        });
    }

    fn bump(&mut self) {
        self.pos += 1;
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
            for _ in word {
                self.bump();
            }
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

    /// The rest of a definition after its annotation: the name, the parameters, `=` and the
    /// body, closed as a `ValueDecl` begun at `m` (Elm's `definition`, the same at the top
    /// level and in `let`).
    fn definition(&mut self, m: Mark) {
        self.bump(); // the defined name
        self.repeat(Self::starts_pattern_term, Self::param);
        if self.eat(TokenKind::Equals) {
            self.expr();
        } else {
            self.error(codes::PARSE_ERROR, "expected `=` in this definition");
            self.missing();
        }
        self.finish(SyntaxKind::ValueDecl, m);
    }

    /// Requires `k` next, in the current declaration.
    fn expect(&mut self, k: TokenKind, what: &str) -> bool {
        if self.eat(k) {
            true
        } else {
            self.error(codes::PARSE_ERROR, &format!("expected {what}"));
            self.missing();
            false
        }
    }

    /// Whether the next tokens are an operator in parentheses, `(op)`, all adjacent (Elm:
    /// `word1 '('`, `Symbol.operator`, `word1 ')'`), and not a reserved one (`.`, `|`, `->`,
    /// `=`, `:`, `Parse/Symbol.hs`). Returns the number of operator characters.
    fn paren_operator(&self) -> Option<usize> {
        if self.peek() != Some(TokenKind::LParen) || !self.continues() {
            return None;
        }
        let mut n = 0;
        while self.peek_at(1 + n).is_some_and(TokenKind::is_op_char) && self.adjacent(1 + n) {
            n += 1;
        }
        let closed =
            n > 0 && self.peek_at(1 + n) == Some(TokenKind::RParen) && self.adjacent(1 + n);
        // A reserved run has no name (see `lex`); `..` has none either, but it is an operator
        // to Elm's `Symbol.operator`, which reserves only `.`, `|`, `->`, `=` and `:`.
        let dot_dot = n == 2 && self.peek_at(1) == Some(TokenKind::Dot);
        (closed && (dot_dot || self.sym_at(1) != NO_SYM)).then_some(n)
    }

    fn span_of_current(&self) -> Span {
        match self.toks.sig.get(self.pos) {
            Some(&t) => {
                let (s, e) = self.toks.range(t);
                Span::new(self.file, s, e)
            }
            None => {
                let end = *self.toks.start.last().unwrap_or(&0);
                Span::new(self.file, end, end)
            }
        }
    }

    /// The span of the significant token at `self.pos + k`.
    fn span_at(&self, k: usize) -> Span {
        match self.toks.sig.get(self.pos + k) {
            Some(&t) => {
                let (s, e) = self.toks.range(t);
                Span::new(self.file, s, e)
            }
            None => self.span_of_current(),
        }
    }

    fn error(&mut self, code: DiagCode, msg: &str) {
        if !self.decl_errored {
            self.decl_errored = true;
            let span = self.span_of_current();
            self.diags.push(Diagnostic::error(Phase::Syntax, code, span, msg));
        }
    }

    /// Wraps every remaining token of the current declaration in an `Error` node.
    fn skip_to_boundary(&mut self) {
        if self.at_boundary() {
            return;
        }
        let m = self.mark();
        while !self.at_boundary() {
            self.bump();
        }
        self.finish(SyntaxKind::Error, m);
    }

    /// Enters one level of nesting; `false` (after one `Limit` diagnostic) beyond [`MAX_DEPTH`].
    fn enter(&mut self) -> bool {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            if !self.limited {
                self.limited = true;
                self.decl_errored = true;
                let span = self.span_of_current();
                self.diags.push(Diagnostic::limit(
                    Phase::Syntax,
                    codes::NESTING_LIMIT,
                    span,
                    format!("this is nested more than {MAX_DEPTH} levels deep"),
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
            self.error(
                codes::PARSE_ERROR,
                "I got stuck here: this does not continue the declaration",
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
        let m = Mark { nodes: 0, first: 0 };
        // The header and every declaration start on a fresh line at column 1
        // (`Parse/Module.hs` `freshLine`); an indented first token is a syntax error.
        if !self.at_end() && !self.at_boundary() {
            self.begin_item();
            self.error(
                codes::DECLARATION_INDENTED,
                "declarations must start at the left edge (column 1)",
            );
            self.skip_to_boundary();
            self.end_item();
        }
        // `chompHeader`: `module`, `port module`, or `effect module` (the `port` and `effect`
        // keywords commit to a header, so a headerless file cannot start with them).
        if matches!(self.peek(), Some(TokenKind::KwModule | TokenKind::KwPort))
            || self.at_ctx(Ctx::Effect)
        {
            self.begin_item();
            self.header();
            self.end_item();
        }
        while self.peek() == Some(TokenKind::KwImport) {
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
            self.error(codes::PARSE_ERROR, "expected a declaration, such as `x = 1`");
        }
        while !self.at_end() {
            self.begin_item();
            self.decl();
            self.end_item();
        }
        self.check_effects();
        // Eof owns the trailing trivia.
        let eof_first = self.after_prev();
        let n_tokens = self.toks.len() as u32;
        self.nodes.push(Node {
            kind: SyntaxKind::Eof,
            flags: 0,
            first_token: eof_first,
            end_token: n_tokens,
            subtree_size: 1,
        });
        let subtree_size = self.nodes.len() as u32 + 1;
        self.nodes.push(Node {
            kind: SyntaxKind::File,
            flags: 0,
            first_token: m.first,
            end_token: n_tokens,
            subtree_size,
        });
    }

    /// Elm's `checkEffects` (`Parse/Module.hs:108-137`), after the whole module parsed: which
    /// headers may have ports, and where effect modules are allowed. A module that already has
    /// a syntax error gets none of these (Elm checks only a module that parsed).
    fn check_effects(&mut self) {
        if self.diags.iter().any(|d| d.phase == Phase::Syntax) {
            return;
        }
        let (opts, port) = (self.opts, self.last_port);
        let problem = match self.effects {
            Effects::Headerless => None,
            Effects::Plain(header) => port.map(|p| {
                if opts.package {
                    (codes::PORTS_IN_PACKAGE, p, "packages cannot declare ports")
                } else {
                    (codes::UNEXPECTED_PORT, header, "only a `port module` can declare ports")
                }
            }),
            Effects::Ports(header) if opts.package => {
                Some((codes::PORTS_IN_PACKAGE, header, "packages cannot have port modules"))
            }
            Effects::Ports(header) => port.is_none().then_some((
                codes::NO_PORTS,
                header,
                "this `port module` declares no ports",
            )),
            Effects::Manager(header) if !opts.kernel => Some((
                codes::EFFECT_OUTSIDE_KERNEL,
                header,
                "effect modules are allowed only in elm and elm-explorations packages",
            )),
            Effects::Manager(header) => port
                .map(|_| (codes::UNEXPECTED_PORT, header, "an effect module cannot declare ports")),
        };
        if let Some((code, span, msg)) = problem {
            self.diags.push(Diagnostic::error(Phase::Syntax, code, span, msg));
        }
    }
}

/// Parses a lexed file. Never fails: problems become diagnostics plus `Error`/`Missing`
/// nodes, and the tree always covers every token.
pub fn parse(
    lexed: Lexed<'_>,
    file: FileId,
    opts: ParseOptions,
) -> (SyntaxTree, LocalInterner<'_>) {
    let Lexed { tokens, mut names, name_syms, diagnostics } = lexed;
    // The name symbol of each significant token, by one merge of the two ascending lists.
    let mut sig_sym = vec![NO_SYM; tokens.sig.len()];
    let mut k = 0;
    for (n, &tok) in name_syms.tokens.iter().enumerate() {
        while k < tokens.sig.len() && tokens.sig[k] < tok {
            k += 1;
        }
        if k < tokens.sig.len() && tokens.sig[k] == tok {
            let (q, name) = name_syms.syms[n];
            sig_sym[k] = if q == NO_QUALIFIER { name } else { NO_SYM - 1 };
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
        limited: false,
        sig_sym,
        ctx_syms,
        effects: Effects::Headerless,
        indent: 0,
        minus_sym,
        first_ok: None,
        last_port: None,
    };
    p.file();
    let Parser { nodes, diags, file, .. } = p;
    let lexical: Vec<u32> = diagnostics.iter().map(|d| d.primary.start).collect();
    let mut all = diagnostics;
    all.extend(diags);
    let mut tree = SyntaxTree { tokens, nodes, name_syms, diagnostics: all };
    // The lexer's errors are their items' too (their spans are exact, unlike a parser error
    // at an item boundary, which `end_item` attributes).
    flag_items_at(&mut tree, &lexical);
    limit_depth(&mut tree, file);
    debug_assert_eq!(tree.verify(), Ok(()));
    (tree, names)
}

/// Sets [`Node::ERRORED`] on each top-level node whose bytes hold one of `offsets` (sorted or
/// not; items are disjoint and in order).
fn flag_items_at(tree: &mut SyntaxTree, offsets: &[u32]) {
    if offsets.is_empty() {
        return;
    }
    let items: Vec<NodeId> = crate::ast::Syntax::root(tree).children_rev().collect();
    let ranges: Vec<(u32, u32, NodeId)> = items
        .into_iter()
        .rev()
        .map(|c| {
            let n = tree.node(c);
            (tree.tokens.start[n.first_token as usize], tree.tokens.start[n.end_token as usize], c)
        })
        .collect();
    for &at in offsets {
        let i = ranges.partition_point(|&(s, _, _)| s <= at);
        if i > 0 && at < ranges[i - 1].1.max(ranges[i - 1].0 + 1) {
            tree.nodes[ranges[i - 1].2.0 as usize].flags |= Node::ERRORED;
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
        let first = i + 1 - tree.nodes[i].subtree_size as usize;
        let (mut c, mut h) = (i, 0);
        while c > first {
            let child = c - 1;
            h = h.max(height[child]);
            c = child + 1 - tree.nodes[child].subtree_size as usize;
        }
        height[i] = h + 1;
    }
    let items: Vec<NodeId> = crate::ast::Syntax::root(tree).children_rev().collect();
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
                match crate::ast::Syntax::new(tree, deep)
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
                format!("this is nested more than {MAX_DEPTH} levels deep"),
            ));
        }
        tree.nodes[item.0 as usize].flags |= Node::ERRORED;
    }
}
