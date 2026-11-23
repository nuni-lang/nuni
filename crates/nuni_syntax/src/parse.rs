//! The parser: significant tokens to a postorder CST, with recovery.
//!
//! Recursive descent over the significant-token view of [`Tokens`]. Elm's layout rule for
//! the M1 subset (`compiler/src/Parse/Space.hs`, `checkIndent`/`checkFreshLine`):
//! a top-level declaration starts at column 1 of a fresh line, and every token of its body
//! is on a column greater than 1. A significant token at column 1 that starts its line
//! therefore ends the current declaration; it is also the recovery point: tokens of a
//! declaration that do not parse are wrapped in an [`SyntaxKind::Error`] node up to there,
//! and the next declaration parses normally.
//!
//! The grammar of the M1 subset:
//!
//! ```text
//! file    ::= header? decl* eof
//! header  ::= "module" ModName "exposing" "(" (".." | item ("," item)*) ")"
//! decl    ::= lower ":" type | lower pat* "=" expr
//! pat     ::= lower | "_"
//! type    ::= btype ("->" type)?
//! btype   ::= Upper | lower | "(" type ")" | "(" ")"
//! expr    ::= "\" pat+ "->" expr | atom atom*
//! atom    ::= literal | lower | "(" expr ")" | "(" ")"
//! ```
//!
//! Anything else is reported as unsupported syntax (Syntax phase) and skipped to the next
//! declaration. Nesting deeper than [`MAX_DEPTH`] gives a `Limit` diagnostic (I5).

use nuni_base::{DiagCode, Diagnostic, FileId, Phase, Span, codes};

use crate::cst::{Node, SyntaxKind, SyntaxTree};
use crate::lex::{COL_MASK, LINE_START, Lexed, TokenKind, Tokens};

/// The deepest syntactic nesting the parser accepts (architecture I5).
pub const MAX_DEPTH: u32 = 512;

struct Parser<'t> {
    toks: &'t Tokens,
    file: FileId,
    pos: usize,
    nodes: Vec<Node>,
    diags: Vec<Diagnostic>,
    depth: u32,
    /// Whether the current declaration already reported an error.
    decl_errored: bool,
    /// Whether the nesting limit fired in the current declaration.
    limited: bool,
}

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

impl<'t> Parser<'t> {
    fn n_sig(&self) -> usize {
        self.toks.sig.len()
    }

    fn peek(&self) -> Option<TokenKind> {
        self.toks.sig_kind.get(self.pos).copied()
    }

    fn peek_at(&self, k: usize) -> Option<TokenKind> {
        self.toks.sig_kind.get(self.pos + k).copied()
    }

    /// Whether the current token starts a new top-level declaration.
    fn at_boundary(&self) -> bool {
        match self.toks.sig_col.get(self.pos) {
            None => true,
            Some(&c) => c & LINE_START != 0 && c & COL_MASK == 1,
        }
    }

    /// Whether the current declaration continues at the current token.
    fn continues(&self) -> bool {
        !self.at_boundary()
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

    /// Whether the significant tokens at `self.pos + k` matches `word`, each byte-adjacent to
    /// the one before (Elm's `word2`: a punctuation word made of operator characters, such as
    /// `->` or `..`).
    fn at_word(&self, k: usize, word: &[TokenKind]) -> bool {
        let at = self.pos + k;
        word.iter().enumerate().all(|(j, &kind)| {
            self.toks.sig_kind.get(at + j) == Some(&kind)
                && (j == 0 || self.toks.sig[at + j - 1] + 1 == self.toks.sig[at + j])
        })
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

    // ---- file structure ----

    fn file(&mut self) {
        let m = Mark { nodes: 0, first: 0 };
        // The header and every declaration start on a fresh line at column 1
        // (`Parse/Module.hs:256`, `freshLine`); an indented first token is a syntax error.
        if self.pos < self.n_sig() && !self.at_boundary() {
            self.decl_errored = false;
            self.error(
                codes::DECLARATION_INDENTED,
                "declarations must start at the left edge (column 1)",
            );
            self.skip_to_boundary();
        }
        if self.peek() == Some(TokenKind::KwModule) {
            self.decl_errored = false;
            self.header();
            if self.continues() {
                self.error(codes::PARSE_ERROR, "unexpected tokens after the module header");
                self.skip_to_boundary();
            }
        }
        // A module has at least one declaration (`Parse/Module.hs`, `chompDecls` parses one
        // before looping), so a header alone is an error at the end of the file.
        if self.pos >= self.n_sig() && self.diags.is_empty() {
            self.decl_errored = false;
            self.error(codes::PARSE_ERROR, "expected a declaration, such as `x = 1`");
        }
        while self.pos < self.n_sig() {
            self.decl_errored = false;
            self.limited = false;
            self.decl();
            if !self.at_boundary() {
                self.error(
                    codes::PARSE_ERROR,
                    "I got stuck here: this does not continue the declaration",
                );
                self.skip_to_boundary();
            }
        }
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

    fn header(&mut self) {
        let m = self.mark();
        self.bump(); // module
        let name = self.mark();
        if matches!(self.peek(), Some(TokenKind::UpperName | TokenKind::QualUpper))
            && self.continues()
        {
            self.bump();
            self.finish(SyntaxKind::ModuleName, name);
        } else {
            self.error(codes::PARSE_ERROR, "expected a module name after `module`");
            self.missing();
        }
        if self.eat(TokenKind::KwExposing) {
            self.exposing();
        } else {
            self.error(codes::PARSE_ERROR, "expected `exposing` after the module name");
            self.missing();
        }
        // The first doc comment after the header, on a fresh line, is the module's
        // documentation (`Parse/Module.hs` `chompModuleDocCommentSpace`), even when a
        // documented declaration follows it.
        if self.peek() == Some(TokenKind::DocComment) && self.at_boundary() {
            self.bump();
        }
        self.finish(SyntaxKind::ModuleHeader, m);
    }

    fn exposing(&mut self) {
        let m = self.mark();
        if !self.eat(TokenKind::LParen) {
            self.error(codes::PARSE_ERROR, "expected `(` to start the exposing list");
            self.missing();
            self.finish(SyntaxKind::Exposing, m);
            return;
        }
        if self.at_word(0, DOT_DOT) && self.continues() {
            let all = self.mark();
            self.eat_word(DOT_DOT);
            self.finish(SyntaxKind::ExposeAll, all);
        } else {
            loop {
                let item = self.mark();
                match self.peek() {
                    Some(TokenKind::LowerName | TokenKind::UpperName) if self.continues() => {
                        self.bump();
                        // `Type(..)` exposes constructors.
                        if self.peek() == Some(TokenKind::LParen) && self.at_word(1, DOT_DOT) {
                            self.bump();
                            self.eat_word(DOT_DOT);
                            if !self.eat(TokenKind::RParen) {
                                self.error(codes::PARSE_ERROR, "expected `)` after `(..`");
                            }
                        }
                        self.finish(SyntaxKind::ExposedName, item);
                    }
                    _ => {
                        self.error(codes::PARSE_ERROR, "expected a name in the exposing list");
                        self.missing();
                        break;
                    }
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        if !self.eat(TokenKind::RParen) {
            self.error(codes::PARSE_ERROR, "expected `)` to close the exposing list");
            self.missing();
        }
        self.finish(SyntaxKind::Exposing, m);
    }

    fn decl(&mut self) {
        let m = self.mark();
        // A doc comment belongs to the declaration after it (`Parse/Declaration.hs:55-62`);
        // the full slot rules come with the module grammar.
        if self.peek() == Some(TokenKind::DocComment) {
            self.bump();
            if self.pos >= self.n_sig() {
                self.error(codes::PARSE_ERROR, "expected a declaration after this doc comment");
                self.finish(SyntaxKind::Error, m);
                return;
            }
        }
        match self.peek() {
            Some(TokenKind::LowerName) if self.peek_at(1) == Some(TokenKind::Colon) => {
                self.bump();
                self.bump();
                self.tipe();
                self.finish(SyntaxKind::Annotation, m);
            }
            Some(TokenKind::LowerName) => {
                self.bump();
                while matches!(self.peek(), Some(TokenKind::LowerName | TokenKind::Underscore))
                    && self.continues()
                {
                    self.pattern();
                }
                if self.eat(TokenKind::Equals) {
                    self.expr();
                } else {
                    self.error(codes::PARSE_ERROR, "expected `=` in this definition");
                    self.missing();
                }
                self.finish(SyntaxKind::ValueDecl, m);
            }
            _ => {
                let (code, msg) = match self.peek() {
                    Some(TokenKind::KwImport | TokenKind::KwType | TokenKind::KwPort) => {
                        (codes::UNSUPPORTED_SYNTAX, "this declaration is not supported yet")
                    }
                    Some(TokenKind::KwModule) => {
                        (codes::PARSE_ERROR, "the module header must come first")
                    }
                    _ => (codes::PARSE_ERROR, "expected a declaration"),
                };
                self.error(code, msg);
                // Consume at least the boundary token itself.
                self.bump();
                while !self.at_boundary() {
                    self.bump();
                }
                self.finish(SyntaxKind::Error, m);
            }
        }
    }

    fn pattern(&mut self) {
        let m = self.mark();
        match self.peek() {
            Some(TokenKind::LowerName) => {
                self.bump();
                self.finish(SyntaxKind::PVar, m);
            }
            Some(TokenKind::Underscore) => {
                self.bump();
                self.finish(SyntaxKind::PAnything, m);
            }
            _ => {
                self.error(codes::PARSE_ERROR, "expected a pattern");
                self.missing();
            }
        }
    }

    fn tipe(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        let m = self.mark();
        self.btype();
        if self.eat_word(ARROW) {
            self.tipe();
            self.finish(SyntaxKind::TArrow, m);
        }
        self.leave();
    }

    fn btype(&mut self) {
        let m = self.mark();
        match self.peek() {
            Some(TokenKind::UpperName | TokenKind::QualUpper) if self.continues() => {
                self.bump();
                if matches!(
                    self.peek(),
                    Some(TokenKind::UpperName | TokenKind::LowerName | TokenKind::LParen)
                ) && self.continues()
                {
                    self.error(codes::UNSUPPORTED_SYNTAX, "type arguments are not supported yet");
                }
                self.finish(SyntaxKind::TCon, m);
            }
            Some(TokenKind::LowerName) if self.continues() => {
                self.bump();
                self.finish(SyntaxKind::TVar, m);
            }
            Some(TokenKind::LParen) if self.continues() => {
                self.bump();
                if self.eat(TokenKind::RParen) {
                    self.finish(SyntaxKind::TCon, m);
                    return;
                }
                self.tipe();
                if !self.eat(TokenKind::RParen) {
                    self.error(codes::PARSE_ERROR, "expected `)`");
                    self.missing();
                }
                self.finish(SyntaxKind::TParen, m);
            }
            _ => {
                self.error(codes::PARSE_ERROR, "expected a type");
                self.missing();
            }
        }
    }

    fn starts_atom(&self) -> bool {
        self.continues()
            && matches!(
                self.peek(),
                Some(
                    TokenKind::Int
                        | TokenKind::Float
                        | TokenKind::String
                        | TokenKind::MultiString
                        | TokenKind::Char
                        | TokenKind::LowerName
                        | TokenKind::QualLower
                        | TokenKind::UpperName
                        | TokenKind::QualUpper
                        | TokenKind::LParen
                )
            )
    }

    fn expr(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        if self.peek() == Some(TokenKind::Backslash) && self.continues() {
            let m = self.mark();
            self.bump();
            if !matches!(self.peek(), Some(TokenKind::LowerName | TokenKind::Underscore)) {
                self.error(codes::PARSE_ERROR, "expected a pattern after `\\`");
            }
            while matches!(self.peek(), Some(TokenKind::LowerName | TokenKind::Underscore))
                && self.continues()
            {
                self.pattern();
            }
            if self.eat_word(ARROW) {
                self.expr();
            } else {
                self.error(codes::PARSE_ERROR, "expected `->` in this lambda");
                self.missing();
            }
            self.finish(SyntaxKind::ELambda, m);
        } else if self.starts_atom() {
            let m = self.mark();
            self.atom();
            let mut args = 0;
            while self.starts_atom() {
                self.atom();
                args += 1;
            }
            if args > 0 {
                self.finish(SyntaxKind::ECall, m);
            }
            if self.peek().is_some_and(|k| k.is_op_char() || k == TokenKind::Backslash)
                && self.continues()
            {
                self.error(codes::UNSUPPORTED_SYNTAX, "operators are not supported yet");
            }
        } else {
            let unsupported = matches!(
                self.peek(),
                Some(
                    TokenKind::KwLet
                        | TokenKind::KwIf
                        | TokenKind::KwCase
                        | TokenKind::LBracket
                        | TokenKind::LBrace
                )
            ) || self.peek().is_some_and(TokenKind::is_op_char);
            if unsupported && self.continues() {
                self.error(codes::UNSUPPORTED_SYNTAX, "this expression is not supported yet");
            } else {
                self.error(codes::PARSE_ERROR, "expected an expression");
            }
            self.missing();
        }
        self.leave();
    }

    fn atom(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        let m = self.mark();
        match self.peek() {
            Some(
                TokenKind::Int
                | TokenKind::Float
                | TokenKind::String
                | TokenKind::MultiString
                | TokenKind::Char,
            ) => {
                self.bump();
                self.finish(SyntaxKind::ELiteral, m);
            }
            Some(
                TokenKind::LowerName
                | TokenKind::QualLower
                | TokenKind::UpperName
                | TokenKind::QualUpper,
            ) => {
                self.bump();
                self.finish(SyntaxKind::EVar, m);
            }
            Some(TokenKind::LParen) => {
                self.bump();
                if self.eat(TokenKind::RParen) {
                    self.finish(SyntaxKind::ELiteral, m);
                } else {
                    self.expr();
                    if self.peek() == Some(TokenKind::Comma) && self.continues() {
                        self.error(codes::UNSUPPORTED_SYNTAX, "tuples are not supported yet");
                    } else if !self.eat(TokenKind::RParen) {
                        self.error(codes::PARSE_ERROR, "expected `)`");
                        self.missing();
                    }
                    self.finish(SyntaxKind::EParen, m);
                }
            }
            _ => self.missing(),
        }
        self.leave();
    }
}

/// Parses a lexed file. Never fails: problems become diagnostics plus `Error`/`Missing`
/// nodes, and the tree always covers every token.
pub fn parse(lexed: Lexed<'_>, file: FileId) -> (SyntaxTree, nuni_base::LocalInterner<'_>) {
    let Lexed { tokens, names, name_syms, diagnostics } = lexed;
    let mut p = Parser {
        toks: &tokens,
        file,
        pos: 0,
        nodes: Vec::new(),
        diags: Vec::new(),
        depth: 0,
        decl_errored: false,
        limited: false,
    };
    p.file();
    let Parser { nodes, diags, .. } = p;
    let mut all = diagnostics;
    all.extend(diags);
    let tree = SyntaxTree { tokens, nodes, name_syms, diagnostics: all };
    debug_assert_eq!(tree.verify(), Ok(()));
    (tree, names)
}
