//! Types (`Parse/Type.hs`).
//!
//! ```text
//! type ::= app ("->" app)*                      -- one flat `TArrow` node when there is an arrow
//! app  ::= Upper term* | term                   -- `TCon` with its arguments
//! term ::= Upper | lower | "()" | "(" type ("," type)* ")" | "{" record "}"
//! ```
//! `()` must have nothing between its parentheses: Elm reads `( )` as the start of a
//! parenthesized type.

use nuni_base::codes;

use super::{ARROW, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;
use crate::messages;

impl Parser<'_> {
    /// Whether a type term can start here.
    pub(super) fn starts_type_term(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                TokenKind::UpperName
                    | TokenKind::QualUpper
                    | TokenKind::LowerName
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

    /// `Upper term*` or a term (`Parse/Type.hs` `app`).
    fn type_app(&mut self) {
        self.applied(Self::starts_type_term, Self::type_term, SyntaxKind::TCon);
    }

    /// One type term (`Parse/Type.hs` `term`).
    pub(super) fn type_term(&mut self) {
        let m = self.mark();
        match self.peek() {
            Some(TokenKind::UpperName | TokenKind::QualUpper) if self.continues() => {
                self.bump();
                self.finish(SyntaxKind::TCon, m);
            }
            Some(TokenKind::LowerName) if self.continues() => {
                self.bump();
                self.finish(SyntaxKind::TVar, m);
            }
            Some(TokenKind::LParen) if self.continues() => {
                self.bump();
                if self.peek() == Some(TokenKind::RParen) && self.adjacent(0) {
                    self.bump();
                    self.finish(SyntaxKind::TUnit, m);
                } else {
                    let n = self.comma_list(Self::tipe);
                    self.expect(TokenKind::RParen, messages::UNCLOSED_PAREN);
                    self.finish(if n == 1 { SyntaxKind::TParen } else { SyntaxKind::TTuple }, m);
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
