//! Patterns (`Parse/Pattern.hs`).
//!
//! ```text
//! pattern ::= part ("::" part)* ("as" lower)?   -- `PCons` is flat; `PAs` wraps the chain
//! part    ::= Upper term* | term                -- `PCtor` with its arguments
//! term    ::= "_" | lower | Upper | int | string | char
//!           | "(" ")" | "(" pattern ("," pattern)* ")" | "[" (pattern ("," pattern)*)? "]"
//!           | "{" (lower ("," lower)*)? "}"
//! ```
//! A float literal is a syntax error in a pattern, and `( )` (with a space) is unit, unlike in
//! types.

use nuni_base::codes;

use super::{CONS, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;

impl Parser<'_> {
    /// Whether a pattern term can start here.
    pub(super) fn starts_pattern_term(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                TokenKind::Underscore
                    | TokenKind::LowerName
                    | TokenKind::UpperName
                    | TokenKind::QualUpper
                    | TokenKind::Int
                    | TokenKind::Float
                    | TokenKind::String
                    | TokenKind::MultiString
                    | TokenKind::Char
                    | TokenKind::LParen
                    | TokenKind::LBracket
                    | TokenKind::LBrace
            )
        )
    }

    /// A full pattern (`Parse/Pattern.hs` `expression`).
    pub(super) fn pattern(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        let m = self.mark();
        self.pattern_part();
        let mut conses = 0;
        while self.eat_word(CONS) {
            self.pattern_part();
            conses += 1;
        }
        if conses > 0 {
            self.finish(SyntaxKind::PCons, m);
        }
        if self.eat(TokenKind::KwAs) {
            if self.peek() == Some(TokenKind::LowerName) && self.continues() {
                self.bump();
            } else {
                self.error(codes::PARSE_ERROR, "expected a name after `as`");
                self.missing();
            }
            self.finish(SyntaxKind::PAs, m);
        }
        self.leave();
    }

    /// `Upper term*` or a term (`exprPart`).
    fn pattern_part(&mut self) {
        if matches!(self.peek(), Some(TokenKind::UpperName | TokenKind::QualUpper))
            && self.continues()
        {
            let m = self.mark();
            self.bump();
            while self.continues() && self.starts_pattern_term() {
                let before = self.pos;
                self.pattern_term();
                if self.pos == before {
                    break; // the nesting limit fired: nothing was consumed
                }
            }
            self.finish(SyntaxKind::PCtor, m);
        } else {
            self.pattern_term();
        }
    }

    /// A parameter or `let` destructuring: one pattern term, counted as a nesting level like a
    /// whole pattern (the terms inside a pattern are counted by [`Parser::pattern`]).
    pub(super) fn param(&mut self) {
        if self.enter() {
            self.pattern_term();
        } else {
            self.missing();
        }
        self.leave();
    }

    /// One pattern term (`Parse/Pattern.hs` `term`).
    fn pattern_term(&mut self) {
        let m = self.mark();
        match self.peek() {
            _ if !self.continues() => {
                self.error(codes::PARSE_ERROR, "expected a pattern");
                self.missing();
            }
            Some(TokenKind::Underscore) => {
                self.bump();
                self.finish(SyntaxKind::PAnything, m);
            }
            Some(TokenKind::LowerName) => {
                self.bump();
                self.finish(SyntaxKind::PVar, m);
            }
            Some(TokenKind::UpperName | TokenKind::QualUpper) => {
                self.bump();
                self.finish(SyntaxKind::PCtor, m);
            }
            Some(TokenKind::Int | TokenKind::String | TokenKind::MultiString | TokenKind::Char) => {
                self.bump();
                self.finish(SyntaxKind::PLiteral, m);
            }
            Some(TokenKind::Float) => {
                self.error(codes::PARSE_ERROR, "a float cannot be a pattern");
                self.bump();
                self.finish(SyntaxKind::PLiteral, m);
            }
            Some(TokenKind::LParen) => {
                self.bump();
                if self.eat(TokenKind::RParen) {
                    self.finish(SyntaxKind::PUnit, m);
                } else {
                    self.pattern();
                    let mut n = 1;
                    while self.eat(TokenKind::Comma) {
                        self.pattern();
                        n += 1;
                    }
                    self.expect(TokenKind::RParen, "`)`");
                    self.finish(if n == 1 { SyntaxKind::PParen } else { SyntaxKind::PTuple }, m);
                }
            }
            Some(TokenKind::LBracket) => {
                self.bump();
                if !self.eat(TokenKind::RBracket) {
                    loop {
                        self.pattern();
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::RBracket, "`]` to close the list pattern");
                }
                self.finish(SyntaxKind::PList, m);
            }
            Some(TokenKind::LBrace) => {
                self.bump();
                if !self.eat(TokenKind::RBrace) {
                    loop {
                        if self.peek() == Some(TokenKind::LowerName) && self.continues() {
                            self.bump();
                        } else {
                            self.error(codes::PARSE_ERROR, "expected a field name");
                            break;
                        }
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::RBrace, "`}` to close the record pattern");
                }
                self.finish(SyntaxKind::PRecord, m);
            }
            _ => {
                self.error(codes::PARSE_ERROR, "expected a pattern");
                self.missing();
            }
        }
    }
}
