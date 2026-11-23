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

    /// A type expression.
    pub(super) fn tipe(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        let m = self.mark();
        self.type_app();
        let mut arrows = 0;
        while self.eat_word(ARROW) {
            self.type_app();
            arrows += 1;
        }
        if arrows > 0 {
            self.finish(SyntaxKind::TArrow, m);
        }
        self.leave();
    }

    /// `Upper term*` or a term (`Parse/Type.hs` `app`).
    fn type_app(&mut self) {
        if matches!(self.peek(), Some(TokenKind::UpperName | TokenKind::QualUpper))
            && self.continues()
        {
            let m = self.mark();
            self.bump();
            while self.continues() && self.starts_type_term() {
                let before = self.pos;
                self.type_term();
                if self.pos == before {
                    break; // the nesting limit fired: nothing was consumed
                }
            }
            self.finish(SyntaxKind::TCon, m);
        } else {
            self.type_term();
        }
    }

    /// One type term (`Parse/Type.hs` `term`).
    pub(super) fn type_term(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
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
                    self.tipe();
                    let mut n = 1;
                    while self.eat(TokenKind::Comma) {
                        self.tipe();
                        n += 1;
                    }
                    self.expect(TokenKind::RParen, "`)`");
                    self.finish(if n == 1 { SyntaxKind::TParen } else { SyntaxKind::TTuple }, m);
                }
            }
            Some(TokenKind::LBrace) if self.continues() => {
                self.bump();
                self.record_type_body();
                self.finish(SyntaxKind::TRecord, m);
            }
            _ => {
                self.error(codes::PARSE_ERROR, "expected a type");
                self.missing();
            }
        }
        self.leave();
    }

    /// After `{`: `}`, or `ext | field, …}`, or `field, …}`.
    fn record_type_body(&mut self) {
        if self.eat(TokenKind::RBrace) {
            return;
        }
        if self.peek() == Some(TokenKind::LowerName)
            && self.peek_at(1) == Some(TokenKind::Bar)
            && self.continues()
            && self.continues_at(1)
        {
            // `{ r | … }`: the extension variable and `|` are the record's own tokens.
            self.bump();
            self.bump();
        }
        loop {
            let f = self.mark();
            if self.peek() == Some(TokenKind::LowerName) && self.continues() {
                self.bump();
                if self.expect(TokenKind::Colon, "`:` after the field name") {
                    self.tipe();
                }
            } else {
                self.error(codes::PARSE_ERROR, "expected a field name");
                self.missing();
            }
            self.finish(SyntaxKind::TField, f);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "`}` to close the record type");
    }
}
