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
use crate::messages;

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

    /// A full pattern (`Parse/Pattern.hs` `expression`), one level of nesting.
    pub(super) fn pattern(&mut self) {
        self.nested(|p| {
            let m = p.mark();
            p.joined(m, CONS, Self::pattern_part, SyntaxKind::PCons);
            if p.eat(TokenKind::KwAs) {
                p.expect(TokenKind::LowerName, messages::MISSING_ALIAS_NAME);
                p.finish(SyntaxKind::PAs, m);
            }
        });
    }

    /// `Upper term*` or a term (`exprPart`).
    fn pattern_part(&mut self) {
        self.applied(Self::starts_pattern_term, Self::pattern_term, SyntaxKind::PCtor);
    }

    /// A parameter or `let` destructuring: one pattern term, counted as a nesting level like a
    /// whole pattern (the terms inside a pattern are counted by [`Parser::pattern`]).
    pub(super) fn param(&mut self) {
        self.nested(Self::pattern_term);
    }

    /// One pattern term (`Parse/Pattern.hs` `term`).
    fn pattern_term(&mut self) {
        let m = self.mark();
        match self.peek() {
            _ if !self.continues() => {
                self.error(codes::PARSE_ERROR, messages::MISSING_PATTERN);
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
                self.error(codes::PARSE_ERROR, messages::FLOAT_PATTERN);
                self.bump();
                self.finish(SyntaxKind::PLiteral, m);
            }
            Some(TokenKind::LParen) => {
                self.bump();
                if self.eat(TokenKind::RParen) {
                    self.finish(SyntaxKind::PUnit, m);
                } else {
                    let n = self.comma_list(Self::pattern);
                    self.expect(TokenKind::RParen, messages::UNCLOSED_PAREN);
                    self.finish(if n == 1 { SyntaxKind::PParen } else { SyntaxKind::PTuple }, m);
                }
            }
            Some(TokenKind::LBracket) => {
                self.bump();
                if !self.eat(TokenKind::RBracket) {
                    self.comma_list(Self::pattern);
                    self.expect(TokenKind::RBracket, messages::UNCLOSED_LIST_PATTERN);
                }
                self.finish(SyntaxKind::PList, m);
            }
            Some(TokenKind::LBrace) => {
                self.bump();
                if !self.eat(TokenKind::RBrace) {
                    loop {
                        if !self.eat(TokenKind::LowerName) {
                            self.error(codes::PARSE_ERROR, messages::MISSING_FIELD_NAME);
                            break;
                        }
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::RBrace, messages::UNCLOSED_RECORD_PATTERN);
                }
                self.finish(SyntaxKind::PRecord, m);
            }
            _ => {
                self.error(codes::PARSE_ERROR, messages::MISSING_PATTERN);
                self.missing();
            }
        }
    }
}
