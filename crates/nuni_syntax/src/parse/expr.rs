//! Expressions: the milestone 1 subset, until the full grammar (milestone 2, checkpoint 5).
//!
//! ```text
//! expr ::= "\" term+ "->" expr | atom atom*
//! atom ::= literal | name | "(" expr ")" | "(" ")"
//! ```
//! Anything else is reported as unsupported syntax (Syntax phase).

use nuni_base::codes;

use super::{ARROW, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;

impl Parser<'_> {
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

    pub(super) fn expr(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        if self.peek() == Some(TokenKind::Backslash) && self.continues() {
            let m = self.mark();
            self.bump();
            if !(self.continues() && self.starts_pattern_term()) {
                self.error(codes::PARSE_ERROR, "expected a pattern after `\\`");
            }
            while self.continues() && self.starts_pattern_term() {
                let before = self.pos;
                self.pattern_term();
                if self.pos == before {
                    break; // the nesting limit fired: nothing was consumed
                }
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
                let before = self.pos;
                self.atom();
                if self.pos == before {
                    break; // the nesting limit fired: nothing was consumed
                }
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
