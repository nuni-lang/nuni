//! Expressions (`Parse/Expression.hs`).
//!
//! ```text
//! expr    ::= let | if | case | lambda
//!           | operand ( op ( operand | let | if | case | lambda ) )*   -- one flat `EBinOps`
//! operand ::= negterm ( term | negarg )*                             -- `ECall` with arguments
//! negterm ::= "-" term | term                                        -- the `-` touching the term
//! term    ::= ( var | record | tuple ) ( "." lower )* | string | number | glsl | list
//!           | accessor | char
//! ```
//!
//! **Layout.** Every token of an expression continues the current construct: its column is
//! past the indent and past 1. `case` branches and `let` definitions set the indent to their
//! first one's column and align on it; the first token of each is checked by that alignment
//! instead ([`Parser::first_ok`]). `let` first backs the indent off to its own column.
//!
//! **Adjacency** follows Elm site by site. Byte adjacency (no trivia between the tokens)
//! decides record access (`accessible`), accessors, prefix negation (`possiblyNegativeTerm`)
//! and the characters of one operator. The position bit (Elm's `Word16` row and column)
//! decides a negated argument (`a -b`, `chompExprEnd`) and the `(` branches (`tuple`).

use nuni_base::codes;

use super::{ARROW, NO_SYM, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;

impl Parser<'_> {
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

    /// Whether `let`, `if`, `case` or a lambda starts here.
    fn starts_block(&self) -> bool {
        self.continues()
            && matches!(
                self.peek(),
                Some(TokenKind::KwLet | TokenKind::KwIf | TokenKind::KwCase | TokenKind::Backslash)
            )
    }

    /// An expression (`expression`).
    pub(super) fn expr(&mut self) {
        if !self.enter() {
            self.missing();
            self.leave();
            return;
        }
        if self.starts_block() {
            self.block();
        } else if self.starts_neg_term() {
            self.chain();
        } else {
            self.error(codes::PARSE_ERROR, "expected an expression");
            self.missing();
        }
        self.leave();
    }

    /// `let`, `if`, `case` or a lambda.
    fn block(&mut self) {
        match self.peek() {
            Some(TokenKind::KwLet) => self.let_expr(),
            Some(TokenKind::KwIf) => self.if_expr(),
            Some(TokenKind::KwCase) => self.case_expr(),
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
                let n = self.mark();
                self.bump();
                if self.continues() && self.term_start_at(0) {
                    self.term();
                } else {
                    self.error(codes::PARSE_ERROR, "expected a term right after this `-`");
                    self.missing();
                }
                self.finish(SyntaxKind::ENegate, n);
            } else if self.starts_term() {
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
            let n = self.op_run(0);
            let o = self.mark();
            for _ in 0..n {
                self.bump();
            }
            self.finish(SyntaxKind::Operator, o);
            ops += 1;
            if self.starts_block() {
                self.block();
                break;
            }
            if !self.starts_neg_term() {
                self.error(codes::PARSE_ERROR, "expected an expression after this operator");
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
                self.error(codes::UNSUPPORTED_SYNTAX, "GLSL is not supported");
                self.bump();
                self.finish(SyntaxKind::EGlsl, m);
                false
            }
            Some(TokenKind::LBracket) => {
                self.list();
                self.finish(SyntaxKind::EList, m);
                false
            }
            Some(TokenKind::LBrace) => {
                let update = self.record();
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
                self.error(codes::PARSE_ERROR, "expected an expression");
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
            self.error(codes::PARSE_ERROR, "expected a field name right after this `.`");
        }
    }

    /// After `(` (`tuple`): unit, an operator reference, a parenthesized expression or a
    /// tuple. Elm's positions decide whether anything stands right after the `(`; inside the
    /// operator branch, the operator's characters and its `)` touch.
    fn paren(&mut self) -> SyntaxKind {
        self.bump(); // (
        // `chompAndCheckIndent`: whatever follows continues the construct, touching or not.
        if !self.continues() {
            self.error(codes::PARSE_ERROR, "expected an expression after `(`");
            self.missing();
            return SyntaxKind::EParen;
        }
        if self.pos_adjacent(0) {
            if self.peek() == Some(TokenKind::RParen) {
                self.bump();
                return SyntaxKind::EUnit;
            }
            if self.peek().is_some_and(TokenKind::is_op_char) {
                let n = self.op_run(0);
                let closed = self.peek_at(n) == Some(TokenKind::RParen) && self.adjacent(n);
                // `..` is an operator to Elm's `Symbol.operator`, though the lexer names no
                // punctuation run.
                let dot_dot = n == 2 && self.peek() == Some(TokenKind::Dot);
                if closed && (dot_dot || !self.reserved_run(0)) {
                    for _ in 0..=n {
                        self.bump();
                    }
                    return SyntaxKind::EOperatorRef;
                }
                // `(-x …)` negates, and `(.x …)` is an accessor (Elm falls through to
                // `expression` for a `.`); any other operator must be closed at once.
                let minus = n == 1 && self.peek() == Some(TokenKind::Minus);
                if !minus && self.peek() != Some(TokenKind::Dot) {
                    self.error(codes::PARSE_ERROR, "expected `)` right after this operator");
                    while self.continues() && self.peek() != Some(TokenKind::RParen) {
                        self.bump();
                    }
                    self.eat(TokenKind::RParen);
                    return SyntaxKind::EOperatorRef;
                }
            }
        }
        self.expr();
        let mut n = 1;
        while self.eat(TokenKind::Comma) {
            self.expr();
            n += 1;
        }
        self.expect(TokenKind::RParen, "`)`");
        if n == 1 { SyntaxKind::EParen } else { SyntaxKind::ETuple }
    }

    /// After `[`: `]` or items (`list`).
    fn list(&mut self) {
        self.bump(); // [
        if self.eat(TokenKind::RBracket) {
            return;
        }
        loop {
            self.expr();
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBracket, "`]` to close the list");
    }

    /// After `{`: `}`, `name | field = e, … }` or `field = e, … }` (`record`). Returns whether
    /// it is an update.
    fn record(&mut self) -> bool {
        self.bump(); // {
        if self.eat(TokenKind::RBrace) {
            return false;
        }
        let update = self.peek() == Some(TokenKind::LowerName)
            && self.continues()
            && self.peek_at(1) == Some(TokenKind::Bar)
            && self.continues_at(1);
        if update {
            self.bump();
            self.bump();
        }
        loop {
            let f = self.mark();
            if self.peek() == Some(TokenKind::LowerName) && self.continues() {
                self.bump();
                if self.expect(TokenKind::Equals, "`=` after the field name") {
                    self.expr();
                }
            } else {
                self.error(codes::PARSE_ERROR, "expected a field name");
                self.missing();
            }
            self.finish(SyntaxKind::EField, f);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "`}` to close the record");
        update
    }

    /// `\pat … -> e` (`function`).
    fn lambda(&mut self) {
        let m = self.mark();
        self.bump(); // \
        if !(self.continues() && self.starts_pattern_term()) {
            self.error(codes::PARSE_ERROR, "expected a pattern after `\\`");
        }
        while self.continues() && self.starts_pattern_term() {
            let before = self.pos;
            self.param();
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
    }

    /// `if c then e else …`, flat over `else if` (`if_`).
    fn if_expr(&mut self) {
        let m = self.mark();
        loop {
            self.bump(); // if
            self.expr();
            if !self.expect(TokenKind::KwThen, "`then`") {
                break;
            }
            self.expr();
            if !self.expect(TokenKind::KwElse, "`else`") {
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
        if !self.expect(TokenKind::KwOf, "`of`") {
            self.finish(SyntaxKind::ECase, m);
            return;
        }
        if !self.continues() {
            self.error(codes::PARSE_ERROR, "expected a pattern after `of`");
            self.missing();
            self.finish(SyntaxKind::ECase, m);
            return;
        }
        let outer = self.indent;
        // `withIndent`: branches align on the first pattern's column.
        self.indent = self.col_at(0).expect("a token");
        loop {
            let before = self.pos;
            let b = self.mark();
            self.first_ok = Some(self.pos);
            self.pattern();
            if self.eat_word(ARROW) {
                self.expr();
            } else {
                self.error(codes::PARSE_ERROR, "expected `->` after this pattern");
                self.missing();
            }
            self.finish(SyntaxKind::CaseBranch, b);
            // `chompCaseEnd`: an aligned token starts another branch only if a pattern starts
            // there; otherwise (an aligned `)`, say) the `case` ends.
            if self.pos == before || !self.aligned() || !self.starts_pattern_term() {
                break;
            }
        }
        self.first_ok = None;
        self.indent = outer;
        self.finish(SyntaxKind::ECase, m);
    }

    /// `let defs in e` (`let_`).
    fn let_expr(&mut self) {
        let m = self.mark();
        let outer = self.indent;
        // `withBacksetIndent 3`: the `let` keyword's own column.
        self.indent = self.col_at(0).expect("a token");
        self.bump(); // let
        if !self.continues() {
            self.error(codes::PARSE_ERROR, "expected a definition after `let`");
            self.missing();
        } else {
            // `withIndent`: definitions align on the first one's column.
            self.indent = self.col_at(0).expect("a token");
            loop {
                let before = self.pos;
                self.let_def();
                // `chompLetDefs`: an aligned token starts another definition only if a name or a
                // pattern starts there.
                if self.pos == before || !self.aligned() || !self.starts_pattern_term() {
                    break;
                }
            }
        }
        self.first_ok = None;
        self.indent = outer;
        if self.expect(TokenKind::KwIn, "`in` after the `let` definitions") {
            self.expr();
        }
        self.finish(SyntaxKind::ELet, m);
    }

    /// One `let` definition: `[name : type]`, then `name args = e` with the annotated name
    /// repeated on an aligned line (`definition`), or `pattern = e` (`destructure`).
    fn let_def(&mut self) {
        let m = self.mark();
        self.first_ok = Some(self.pos);
        if self.peek() == Some(TokenKind::LowerName) {
            let name = self.sym_at(0);
            if self.peek_at(1) == Some(TokenKind::Colon) && self.continues_at(1) {
                let a = self.mark();
                self.bump(); // name
                self.bump(); // :
                self.tipe();
                self.finish(SyntaxKind::Annotation, a);
                if !(self.aligned()
                    && self.peek() == Some(TokenKind::LowerName)
                    && self.sym_at(0) == name)
                {
                    self.error(
                        codes::ANNOTATION_NAME_MISMATCH,
                        "a type annotation must be followed by the definition of the same name",
                    );
                    self.finish(SyntaxKind::ValueDecl, m);
                    return;
                }
            }
            self.bump(); // the defined name
            while self.continues() && self.starts_pattern_term() {
                let before = self.pos;
                self.param();
                if self.pos == before {
                    break; // the nesting limit fired: nothing was consumed
                }
            }
            if self.eat(TokenKind::Equals) {
                self.expr();
            } else {
                self.error(codes::PARSE_ERROR, "expected `=` in this definition");
                self.missing();
            }
            self.finish(SyntaxKind::ValueDecl, m);
        } else if self.starts_pattern_term() {
            self.param();
            if self.eat(TokenKind::Equals) {
                self.expr();
            } else {
                self.error(codes::PARSE_ERROR, "expected `=` after this pattern");
                self.missing();
            }
            self.finish(SyntaxKind::LetDestructure, m);
        } else {
            self.error(codes::PARSE_ERROR, "expected a definition");
            self.missing();
        }
    }
}
