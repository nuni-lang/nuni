//! Expressions (`Parse/Expression.hs`).
//!
//! ```text
//! expr    ::= let | if | case | lambda | do
//!           | operand ( op ( operand | let | if | case | lambda | do ) )*   -- one flat `EBinOps`
//! operand ::= negterm ( term | negarg )*                             -- `ECall` with arguments
//! negterm ::= "-" term | term                                        -- the `-` touching the term
//! term    ::= ( var | record | tuple ) ( "." lower )* | string | number | glsl | list
//!           | accessor | char
//! ```
//!
//! **Layout.** Every token of an expression continues the current construct: its column is
//! past the indent and past 1. `case` branches and `let` definitions set the indent to their
//! first one's column and align on it; the first token of each is checked by that alignment
//! instead ([`Parser::first_ok`]). `let` first backs the indent off to its own column. The lines
//! of a `do` align in the same way.
//!
//! **Adjacency** follows Elm site by site. Byte adjacency (no trivia between the tokens)
//! decides record access (`accessible`), accessors, prefix negation (`possiblyNegativeTerm`)
//! and the characters of one operator. The position bit (Elm's row and column)
//! decides a negated argument (`a -b`, `chompExprEnd`) and the `(` branches (`tuple`).

use nuni_base::codes;

use super::{ARROW, BIND, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;
use crate::messages;

impl Parser<'_> {
    /// Whether a term starts at `self.pos + k` (by kind only).
    fn term_start_at(&self, k: usize) -> bool {
        match self.peek_at(k) {
            Some(
                TokenKind::LowerName
                | TokenKind::QualLower
                | TokenKind::UpperName
                | TokenKind::QualUpper
                | TokenKind::Int
                | TokenKind::Float
                | TokenKind::String
                | TokenKind::MultiString
                | TokenKind::Char
                | TokenKind::Glsl
                | TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace,
            ) => true,
            // An accessor: a `.` touching a lower name.
            Some(TokenKind::Dot) => {
                self.adjacent(k + 1) && self.peek_at(k + 1) == Some(TokenKind::LowerName)
            }
            _ => false,
        }
    }

    /// Whether a term starts here, in the current construct.
    fn starts_term(&self) -> bool {
        self.continues() && self.term_start_at(0)
    }

    /// Whether a possibly negative term starts here: a term, or `-` touching a term.
    fn starts_neg_term(&self) -> bool {
        self.starts_term()
            || (self.continues()
                && self.peek() == Some(TokenKind::Minus)
                && self.adjacent(1)
                && self.term_start_at(1))
    }

    /// Whether `let`, `if`, `case`, a lambda or `do` starts here.
    fn starts_block(&self) -> bool {
        self.continues()
            && matches!(
                self.peek(),
                Some(
                    TokenKind::KwLet
                        | TokenKind::KwIf
                        | TokenKind::KwCase
                        | TokenKind::Backslash
                        | TokenKind::KwDo
                )
            )
    }

    /// An expression (`expression`), one level of nesting.
    pub(super) fn expr(&mut self) {
        self.nested(|p| {
            if p.starts_block() {
                p.block();
            } else if p.starts_neg_term() {
                p.chain();
            } else {
                p.error(codes::PARSE_ERROR, messages::MISSING_EXPRESSION);
                p.missing();
            }
        });
    }

    /// `let`, `if`, `case`, a lambda or `do`.
    fn block(&mut self) {
        match self.peek() {
            Some(TokenKind::KwLet) => self.let_expr(),
            Some(TokenKind::KwIf) => self.if_expr(),
            Some(TokenKind::KwCase) => self.case_expr(),
            Some(TokenKind::KwDo) => self.do_expr(),
            _ => self.lambda(),
        }
    }

    /// `-term` (touching) or a term.
    fn neg_term(&mut self) {
        if self.peek() == Some(TokenKind::Minus) && !self.term_start_at(0) {
            let m = self.mark();
            self.bump();
            self.term();
            self.finish(SyntaxKind::ENegate, m);
        } else {
            self.term();
        }
    }

    /// `chompExprEnd`'s negative argument: the operator is exactly `-`, does not touch what
    /// precedes it, and touches what follows (Elm compares positions). Elm then commits: a
    /// term must follow ([`Parser::application`]).
    fn at_negated_argument(&self) -> bool {
        self.continues()
            && self.peek() == Some(TokenKind::Minus)
            && self.sym_at(0) == self.minus_sym
            && !self.pos_adjacent(0)
            && self.pos_adjacent(1)
    }

    /// An operand with its arguments: one `ECall` when there are arguments.
    fn application(&mut self) {
        let m = self.mark();
        self.neg_term();
        let mut args = 0;
        loop {
            let before = self.pos;
            if self.at_negated_argument() {
                let neg = self.mark();
                self.bump();
                if self.continues() && self.term_start_at(0) {
                    self.term();
                } else {
                    self.error(codes::PARSE_ERROR, messages::MISSING_NEGATED_TERM);
                    self.missing();
                }
                self.finish(SyntaxKind::ENegate, neg);
            } else if self.starts_term()
                || (self.continues() && self.peek() == Some(TokenKind::Dot))
            {
                // A `.` here is an accessor to Elm, which commits to it at the dot
                // (`Parse/Expression.hs` `accessor`): `a .| b` is a syntax error, so an
                // operator that starts with `.` is never usable infix.
                self.term();
            } else {
                break;
            }
            if self.pos == before {
                break; // the nesting limit fired: nothing was consumed
            }
            args += 1;
        }
        if args > 0 {
            self.finish(SyntaxKind::ECall, m);
        }
    }

    /// Operands separated by operators, flat (`chompExprEnd`). The last operand may be a
    /// `let`, `if`, `case` or lambda.
    fn chain(&mut self) {
        let m = self.mark();
        self.application();
        let mut ops = 0;
        while self.continues()
            && self.peek().is_some_and(TokenKind::is_op_char)
            && !self.reserved_run(0)
        {
            let o = self.mark();
            self.bump_n(self.op_run(0));
            self.finish(SyntaxKind::Operator, o);
            ops += 1;
            if self.starts_block() {
                self.block();
                break;
            }
            if !self.starts_neg_term() {
                self.error(codes::PARSE_ERROR, messages::MISSING_OPERAND);
                self.missing();
                break;
            }
            let before = self.pos;
            self.application();
            if self.pos == before {
                break;
            }
        }
        if ops > 0 {
            self.finish(SyntaxKind::EBinOps, m);
        }
    }

    /// A term, then field accesses for variables, records and tuples (`accessible`).
    fn term(&mut self) {
        let m = self.mark();
        let accessible = match self.peek() {
            Some(
                TokenKind::LowerName
                | TokenKind::QualLower
                | TokenKind::UpperName
                | TokenKind::QualUpper,
            ) => {
                self.bump();
                self.finish(SyntaxKind::EVar, m);
                true
            }
            Some(
                TokenKind::Int
                | TokenKind::Float
                | TokenKind::String
                | TokenKind::MultiString
                | TokenKind::Char,
            ) => {
                self.bump();
                self.finish(SyntaxKind::ELiteral, m);
                false
            }
            Some(TokenKind::Glsl) => {
                self.error(codes::UNSUPPORTED_SYNTAX, messages::GLSL_UNSUPPORTED);
                self.bump();
                self.finish(SyntaxKind::EGlsl, m);
                false
            }
            Some(TokenKind::LBracket) => {
                self.list(Self::expr, messages::UNCLOSED_LIST);
                self.finish(SyntaxKind::EList, m);
                false
            }
            Some(TokenKind::LBrace) => {
                self.bump(); // {
                let update = self.record_fields(
                    (TokenKind::Equals, messages::MISSING_FIELD_EQUALS),
                    Self::expr,
                    SyntaxKind::EField,
                    messages::UNCLOSED_RECORD,
                );
                self.finish(
                    if update { SyntaxKind::ERecordUpdate } else { SyntaxKind::ERecord },
                    m,
                );
                true
            }
            Some(TokenKind::LParen) => {
                let kind = self.paren();
                self.finish(kind, m);
                // Elm applies `accessible` to every `tuple` result, `(+)` included.
                true
            }
            Some(TokenKind::Dot) => {
                self.bump();
                self.field_name();
                self.finish(SyntaxKind::EAccessor, m);
                false
            }
            _ => {
                self.error(codes::PARSE_ERROR, messages::MISSING_EXPRESSION);
                self.missing();
                false
            }
        };
        if accessible {
            // `e.field`: the `.` touches the term (no check of indentation: Elm's `word1`).
            // Each access wraps the previous one, one CST level each, so each counts.
            let mut levels = 0;
            while self.peek() == Some(TokenKind::Dot) && self.adjacent(0) {
                levels += 1;
                if !self.enter() {
                    break;
                }
                self.bump();
                self.field_name();
                self.finish(SyntaxKind::EAccess, m);
            }
            for _ in 0..levels {
                self.leave();
            }
        }
    }

    /// The lower name touching a `.` (`Var.lower`: never a reserved word).
    fn field_name(&mut self) {
        if self.peek() == Some(TokenKind::LowerName) && self.adjacent(0) {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, messages::MISSING_ACCESSOR_FIELD);
        }
    }

    /// After `(` (`tuple`): unit, an operator reference, a parenthesized expression or a
    /// tuple. Elm's positions decide whether anything stands right after the `(`; inside the
    /// operator branch, the operator's characters and its `)` touch.
    fn paren(&mut self) -> SyntaxKind {
        self.bump(); // (
        // `chompAndCheckIndent`: whatever follows continues the construct, touching or not.
        if !self.continues() {
            self.error(codes::PARSE_ERROR, messages::MISSING_PARENTHESIZED);
            self.missing();
            return SyntaxKind::EParen;
        }
        if self.pos_adjacent(0) {
            if self.peek() == Some(TokenKind::RParen) {
                self.bump();
                return SyntaxKind::EUnit;
            }
            if self.peek().is_some_and(TokenKind::is_op_char) {
                if let Some(n) = self.closed_operator(0) {
                    self.bump_n(n + 1);
                    return SyntaxKind::EOperatorRef;
                }
                // `(-x …)` negates, and `(.x …)` is an accessor (Elm falls through to
                // `expression` for a `.`); any other operator must be closed at once.
                let minus = self.op_run(0) == 1 && self.peek() == Some(TokenKind::Minus);
                if !minus && self.peek() != Some(TokenKind::Dot) {
                    self.error(codes::PARSE_ERROR, messages::UNCLOSED_OPERATOR_REF);
                    while self.continues() && self.peek() != Some(TokenKind::RParen) {
                        self.bump();
                    }
                    self.eat(TokenKind::RParen);
                    return SyntaxKind::EOperatorRef;
                }
            }
        }
        self.parenthesized(Self::expr, SyntaxKind::EParen, SyntaxKind::ETuple)
    }

    /// `\pat … -> e` (`function`).
    fn lambda(&mut self) {
        let m = self.mark();
        self.bump(); // \
        if !(self.continues() && self.starts_pattern_term()) {
            self.error(codes::PARSE_ERROR, messages::MISSING_LAMBDA_PATTERN);
        }
        self.repeat(Self::starts_pattern_term, Self::param);
        if self.expect_word(ARROW, messages::MISSING_LAMBDA_ARROW) {
            self.expr();
        }
        self.finish(SyntaxKind::ELambda, m);
    }

    /// `if c then e else …`, flat over `else if` (`if_`).
    fn if_expr(&mut self) {
        let m = self.mark();
        loop {
            self.bump(); // if
            self.expr();
            if !self.expect(TokenKind::KwThen, messages::MISSING_THEN) {
                break;
            }
            self.expr();
            if !self.expect(TokenKind::KwElse, messages::MISSING_ELSE) {
                break;
            }
            if self.peek() == Some(TokenKind::KwIf) && self.continues() {
                continue;
            }
            self.expr();
            break;
        }
        self.finish(SyntaxKind::EIf, m);
    }

    /// `case e of` and branches aligned on the first (`case_`).
    fn case_expr(&mut self) {
        let m = self.mark();
        self.bump(); // case
        self.expr();
        if !self.expect(TokenKind::KwOf, messages::MISSING_OF) {
            self.finish(SyntaxKind::ECase, m);
            return;
        }
        self.aligned_block(
            Self::case_branch,
            Self::starts_pattern_term,
            messages::MISSING_CASE_PATTERN,
        );
        self.finish(SyntaxKind::ECase, m);
    }

    /// `pattern -> e`.
    fn case_branch(&mut self) {
        let b = self.mark();
        self.pattern();
        if self.expect_word(ARROW, messages::MISSING_BRANCH_ARROW) {
            self.expr();
        }
        self.finish(SyntaxKind::CaseBranch, b);
    }

    /// `let defs in e` (`let_`).
    fn let_expr(&mut self) {
        let m = self.mark();
        let outer = self.indent;
        // `withBacksetIndent 3`: the `let` keyword's own column.
        self.indent = self.col_at(0).expect("a token");
        self.bump(); // let
        self.aligned_block(Self::let_def, Self::starts_pattern_term, messages::EMPTY_LET);
        self.first_ok = None;
        self.indent = outer;
        if self.expect(TokenKind::KwIn, messages::MISSING_IN) {
            self.expr();
        }
        self.finish(SyntaxKind::ELet, m);
    }

    /// Whether this starts a line of the innermost `do`.
    fn at_do_line(&self) -> bool {
        self.do_column == Some(self.indent) && self.aligned()
    }

    /// `do` and lines aligned on the first, the last of them the block's value. Each line is in
    /// what the lines before it find, so each counts a level of nesting.
    fn do_expr(&mut self) {
        let m = self.mark();
        self.bump(); // do
        if !self.continues() {
            self.error(codes::PARSE_ERROR, messages::EMPTY_DO);
            self.missing();
            self.finish(SyntaxKind::EDo, m);
            return;
        }
        let (depth, column) = (self.depth, self.do_column);
        self.do_column = self.col_at(0);
        self.aligned_block(Self::do_line, Self::starts_do_line, messages::EMPTY_DO);
        self.do_column = column;
        self.depth = depth;
        if let Some(last) = self.nodes.last()
            && matches!(last.kind, SyntaxKind::DoBind | SyntaxKind::DoLet)
        {
            let line = self.toks.sig.partition_point(|&t| t < last.first_token);
            self.error_at(codes::PARSE_ERROR, line, messages::NO_LAST_STEP);
            self.missing();
        }
        self.finish(SyntaxKind::EDo, m);
    }

    /// Whether a line of a `do` starts here, by the kind of its first token: what else stands
    /// at the lines' column ends the block.
    fn starts_do_line(&self) -> bool {
        self.term_start_at(0)
            || matches!(
                self.peek(),
                Some(
                    TokenKind::Underscore
                        | TokenKind::Minus
                        | TokenKind::KwLet
                        | TokenKind::KwIf
                        | TokenKind::KwCase
                        | TokenKind::Backslash
                        | TokenKind::KwDo
                )
            )
    }

    /// `pattern <- e`, `let` and its definitions, or an expression.
    fn do_line(&mut self) {
        if !self.enter() {
            return;
        }
        if self.peek() == Some(TokenKind::KwLet) {
            self.do_let();
        } else if self.at_bind() {
            let m = self.mark();
            self.pattern();
            if self.expect_word(BIND, messages::MISSING_BIND_ARROW) {
                if self.continues() {
                    self.expr();
                } else {
                    self.error(codes::PARSE_ERROR, messages::MISSING_STEP);
                    self.missing();
                }
            }
            self.finish(SyntaxKind::DoBind, m);
        } else {
            self.expr();
            if self.continues() && self.at_word(0, &[TokenKind::Equals]) {
                self.error(codes::PARSE_ERROR, messages::DEFINITION_IN_DO);
            }
        }
    }

    /// Whether a `<-` follows a pattern here: only what a pattern may hold stands before it.
    fn at_bind(&self) -> bool {
        let mut k = 0;
        while k == 0 || self.continues_at(k) {
            match self.peek_at(k) {
                Some(TokenKind::Lt) => return self.at_word(k, BIND) && self.op_run(k) == 2,
                Some(TokenKind::Minus | TokenKind::Colon | TokenKind::Underscore | TokenKind::KwAs)
                | Some(TokenKind::Comma | TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace) => {}
                Some(TokenKind::Dot) => return false,
                _ if self.term_start_at(k) => {}
                _ => return false,
            }
            k += 1;
        }
        false
    }

    /// `let` and its definitions, or, with an `in` after them, a `let` expression.
    fn do_let(&mut self) {
        let m = self.mark();
        self.bump(); // let
        self.aligned_block(Self::let_def, Self::starts_pattern_term, messages::EMPTY_LET);
        if self.peek() != Some(TokenKind::KwIn) {
            self.finish(SyntaxKind::DoLet, m);
            return;
        }
        if self.expect(TokenKind::KwIn, messages::MISSING_IN) {
            // The body may stand under the `in`.
            if self.at_do_line() {
                self.first_ok = Some(self.pos);
            }
            self.expr();
        }
        self.finish(SyntaxKind::ELet, m);
    }

    /// One `let` definition: `[name : type]`, then `name args = e` with the annotated name
    /// repeated on an aligned line (`definition`), or `pattern = e` (`destructure`).
    fn let_def(&mut self) {
        let m = self.mark();
        if self.peek() == Some(TokenKind::LowerName) {
            let name = self.sym_at(0);
            // The definition repeats the annotated name on an aligned line.
            if self.annotation() && !self.at_definition_of(name) {
                self.error(codes::ANNOTATION_NAME_MISMATCH, messages::ANNOTATION_NAME_MISMATCH);
                self.finish(SyntaxKind::ValueDecl, m);
                return;
            }
            self.definition(m);
        } else if self.starts_pattern_term() {
            self.param();
            if self.expect(TokenKind::Equals, messages::MISSING_DESTRUCTURE_EQUALS) {
                self.expr();
            }
            self.finish(SyntaxKind::LetDestructure, m);
        } else {
            self.error(codes::PARSE_ERROR, messages::MISSING_DEFINITION);
            self.missing();
        }
    }
}
