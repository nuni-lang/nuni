//! Types, and the contexts in front of them.
//!
//! ```text
//! type       ::= app ("->" app)*                  -- one flat `TArrow` node when there is an arrow
//! app        ::= Upper term* | lower term* | term -- `TCon` or `TApp` with its arguments
//! term       ::= Upper | lower | "()" | "(" type ("," type)* ")" | "{" record "}"
//! context    ::= ( constraint | "(" constraint ("," constraint)+ ")" ) "=>"
//! constraint ::= Upper term                       -- a class applied to one type
//! ```
//! `()` must have nothing between its parentheses: Elm reads `( )` as the start of a
//! parenthesized type.

use nuni_base::codes;

use super::{ARROW, Ctx, FAT_ARROW, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;
use crate::messages;

impl Parser<'_> {
    /// Whether a type variable is next: a lower name, but not `where` or `deriving`, which end
    /// types.
    pub(super) fn at_type_variable(&self) -> bool {
        self.type_variable_at(0)
    }

    fn type_variable_at(&self, k: usize) -> bool {
        self.peek_at(k) == Some(TokenKind::LowerName)
            && !self.at_ctx_at(k, Ctx::Where)
            && !self.at_ctx_at(k, Ctx::Deriving)
    }

    /// Whether a type term can start here.
    pub(super) fn starts_type_term(&self) -> bool {
        self.at_type_variable()
            || matches!(
                self.peek(),
                Some(
                    TokenKind::UpperName
                        | TokenKind::QualUpper
                        | TokenKind::LParen
                        | TokenKind::LBrace
                )
            )
    }

    /// A type expression, one level of nesting.
    pub(super) fn tipe(&mut self) {
        self.nested(|p| {
            let m = p.mark();
            p.joined(m, ARROW, Self::type_app, SyntaxKind::TArrow);
        });
    }

    /// `Upper term*`, `lower term*` or a term: a variable with arguments is a `TApp`.
    fn type_app(&mut self) {
        if !self.at_type_variable() || !self.continues() {
            self.applied(Self::starts_type_term, Self::type_term, SyntaxKind::TCon);
            return;
        }
        let m = self.mark();
        self.bump();
        let head = self.pos;
        self.repeat(Self::starts_type_term, Self::type_term);
        self.finish(if self.pos == head { SyntaxKind::TVar } else { SyntaxKind::TApp }, m);
    }

    /// `ctx =>` in front of a type or a class or instance head, if one starts here
    /// ([`Parser::starts_context`]): one constraint, or several in parentheses.
    pub(super) fn context(&mut self) {
        if !self.starts_context() {
            return;
        }
        let m = self.mark();
        if self.peek() == Some(TokenKind::LParen) {
            let open = self.pos;
            self.bump();
            if self.comma_list(Self::constraint) == 1 {
                self.error_at(codes::PARSE_ERROR, open, messages::ONE_CONSTRAINT_IN_PARENS);
            }
            self.expect(TokenKind::RParen, messages::UNCLOSED_PAREN);
        } else {
            self.constraint();
        }
        self.expect_word(FAT_ARROW, messages::MISSING_FAT_ARROW);
        self.finish(SyntaxKind::Context, m);
    }

    /// Whether a context starts here: `=>` stands at bracket depth 0 before what can only be
    /// a type ends (an arrow, a keyword, any other punctuation, or a token that does not
    /// continue the construct). One look ahead per annotation and class or instance head.
    fn starts_context(&self) -> bool {
        let (mut k, mut depth) = (0, 0u32);
        loop {
            if !self.continues_at(k) {
                return false;
            }
            match self.peek_at(k) {
                Some(TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace) => depth += 1,
                Some(TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace) if depth > 0 => {
                    depth -= 1;
                }
                Some(TokenKind::Equals) => return depth == 0 && self.at_word(k, FAT_ARROW),
                Some(TokenKind::Minus) if depth == 0 && self.at_word(k, ARROW) => return false,
                Some(
                    TokenKind::UpperName
                    | TokenKind::QualUpper
                    | TokenKind::Comma
                    | TokenKind::Colon
                    | TokenKind::Bar
                    | TokenKind::Minus
                    | TokenKind::Gt,
                ) => {}
                _ if self.type_variable_at(k) => {}
                _ => return false,
            }
            k += 1;
        }
    }

    /// `Class type`, a `Constraint`: a class applied to one type term (in a context, and as an
    /// instance's head).
    pub(super) fn constraint(&mut self) {
        let m = self.mark();
        if self.at_upper() {
            self.bump();
            self.type_term();
        } else {
            self.error(codes::PARSE_ERROR, messages::MISSING_CLASS_NAME);
            self.missing();
        }
        self.finish(SyntaxKind::Constraint, m);
    }

    /// One type term (`Parse/Type.hs` `term`).
    pub(super) fn type_term(&mut self) {
        let m = self.mark();
        match self.peek() {
            Some(TokenKind::UpperName | TokenKind::QualUpper) if self.continues() => {
                self.bump();
                self.finish(SyntaxKind::TCon, m);
            }
            Some(TokenKind::LowerName) if self.at_type_variable() && self.continues() => {
                self.bump();
                self.finish(SyntaxKind::TVar, m);
            }
            Some(TokenKind::LParen) if self.continues() => {
                self.bump();
                if self.peek() == Some(TokenKind::RParen) && self.adjacent(0) {
                    self.bump();
                    self.finish(SyntaxKind::TUnit, m);
                } else {
                    let kind =
                        self.parenthesized(Self::tipe, SyntaxKind::TParen, SyntaxKind::TTuple);
                    self.finish(kind, m);
                }
            }
            Some(TokenKind::LBrace) if self.continues() => {
                self.bump();
                self.record_fields(
                    (TokenKind::Colon, messages::MISSING_FIELD_COLON),
                    Self::tipe,
                    SyntaxKind::TField,
                    messages::UNCLOSED_RECORD_TYPE,
                );
                self.finish(SyntaxKind::TRecord, m);
            }
            _ => {
                self.error(codes::PARSE_ERROR, messages::MISSING_TYPE);
                self.missing();
            }
        }
    }
}
