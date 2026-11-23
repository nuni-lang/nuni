//! Module structure: the header, imports, infix declarations and top-level declarations
//! (`Parse/Module.hs`, `Parse/Declaration.hs`).

use nuni_base::{Span, codes};

use super::{Ctx, DOT_DOT, Effects, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;

impl Parser<'_> {
    /// The span from the significant token at `from` to the current one (exclusive).
    fn span_from(&self, from: usize) -> Span {
        let s = self.toks.range(self.toks.sig[from]).0;
        let e = self.toks.range(self.toks.sig[self.pos.max(from + 1) - 1]).1;
        Span::new(self.file, s, e)
    }

    /// `module …`, `port module …` or `effect module … where { … }` (`chompHeader`), then the
    /// module's doc comment if one follows on a fresh line (`chompModuleDocCommentSpace`).
    pub(super) fn header(&mut self) {
        let m = self.mark();
        let start = self.pos;
        // The header's first token is at the item's start (a boundary), so it is consumed
        // directly; `module` after `port` or `effect` must continue the line.
        let kind = match self.peek() {
            Some(TokenKind::KwModule) => 1,
            Some(TokenKind::KwPort) => 2,
            _ => 3,
        };
        self.bump();
        if kind != 1 && !self.eat(TokenKind::KwModule) {
            self.error(codes::PARSE_ERROR, "expected `module`");
            self.finish(SyntaxKind::ModuleHeader, m);
            return;
        }
        let span = self.span_from(start);
        self.effects = match kind {
            1 => Effects::Plain(span),
            2 => Effects::Ports(span),
            _ => Effects::Manager(span),
        };
        self.module_name();
        if kind == 3 {
            self.effect_manager();
        }
        if self.expect(TokenKind::KwExposing, "`exposing` after the module name") {
            self.exposing();
        }
        // The first doc comment after the header, on a fresh line, is the module's
        // documentation, even when a documented declaration follows it.
        if self.peek() == Some(TokenKind::DocComment) && self.at_boundary() {
            self.bump();
            if !self.at_end() && self.continues() {
                self.error(
                    codes::PARSE_ERROR,
                    "the module doc comment must be followed by a new line",
                );
            }
        }
        self.finish(SyntaxKind::ModuleHeader, m);
    }

    /// A module name: `A` or `A.B.C` (`Var.moduleName`).
    fn module_name(&mut self) {
        let m = self.mark();
        if matches!(self.peek(), Some(TokenKind::UpperName | TokenKind::QualUpper))
            && self.continues()
        {
            self.bump();
            self.finish(SyntaxKind::ModuleName, m);
        } else {
            self.error(codes::PARSE_ERROR, "expected a module name");
            self.missing();
        }
    }

    /// `where { command = C }`, `{ subscription = S }`, or both in either order (`chompManager`).
    fn effect_manager(&mut self) {
        let m = self.mark();
        if !self.expect(TokenKind::KwWhere, "`where` in an effect module header")
            || !self.expect(TokenKind::LBrace, "`{` after `where`")
        {
            self.finish(SyntaxKind::EffectManager, m);
            return;
        }
        let first = self.manager_field(None);
        if self.eat(TokenKind::Comma) {
            self.manager_field(first);
        }
        self.expect(TokenKind::RBrace, "`}` to close the effect manager");
        self.finish(SyntaxKind::EffectManager, m);
    }

    /// `command = C` or `subscription = S`, not the same as `other`. Returns which.
    fn manager_field(&mut self, other: Option<Ctx>) -> Option<Ctx> {
        let m = self.mark();
        let which = [Ctx::Command, Ctx::Subscription]
            .into_iter()
            .find(|&w| Some(w) != other && self.at_ctx(w) && self.continues());
        let Some(w) = which else {
            self.error(codes::PARSE_ERROR, "expected `command = …` or `subscription = …`");
            self.missing();
            return None;
        };
        self.bump();
        self.expect(TokenKind::Equals, "`=`");
        if self.peek() == Some(TokenKind::UpperName) && self.continues() {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, "expected a type name");
            self.missing();
        }
        self.finish(SyntaxKind::ManagerField, m);
        Some(w)
    }

    /// `(..)` or `(item, …)` (`Parse/Module.hs` `exposing`).
    pub(super) fn exposing(&mut self) {
        let m = self.mark();
        if !self.expect(TokenKind::LParen, "`(` to start the exposing list") {
            self.finish(SyntaxKind::Exposing, m);
            return;
        }
        if self.at_word(0, DOT_DOT) && self.continues() {
            let all = self.mark();
            self.eat_word(DOT_DOT);
            self.finish(SyntaxKind::ExposeAll, all);
        } else {
            loop {
                if !self.exposed() {
                    break;
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen, "`)` to close the exposing list");
        self.finish(SyntaxKind::Exposing, m);
    }

    /// One exposed item: `lower`, `(op)`, `Upper` or `Upper(..)` (`chompExposed`, `privacy`).
    fn exposed(&mut self) -> bool {
        let m = self.mark();
        if let Some(n) = self.paren_operator() {
            for _ in 0..n + 2 {
                self.bump();
            }
            self.finish(SyntaxKind::ExposedOperator, m);
            return true;
        }
        match self.peek() {
            Some(TokenKind::LowerName) if self.continues() => {
                self.bump();
                self.finish(SyntaxKind::ExposedName, m);
                true
            }
            Some(TokenKind::UpperName) if self.continues() => {
                self.bump();
                // `Type(..)` or `Type ( .. )`: spaces are allowed here.
                if self.peek() == Some(TokenKind::LParen)
                    && self.continues()
                    && self.at_word(1, DOT_DOT)
                {
                    self.bump();
                    self.eat_word(DOT_DOT);
                    self.expect(TokenKind::RParen, "`)` after `(..`");
                }
                self.finish(SyntaxKind::ExposedName, m);
                true
            }
            _ => {
                self.error(codes::PARSE_ERROR, "expected a name in the exposing list");
                self.missing();
                false
            }
        }
    }

    /// `import A.B [as C] [exposing (…)]`, ending at a fresh line (`chompImport`).
    pub(super) fn import(&mut self) {
        let m = self.mark();
        self.bump(); // import
        self.module_name();
        if self.continues() && self.peek() == Some(TokenKind::KwAs) {
            let a = self.mark();
            self.bump();
            if self.peek() == Some(TokenKind::UpperName) && self.continues() {
                self.bump();
            } else {
                self.error(codes::PARSE_ERROR, "expected a module alias after `as`");
                self.missing();
            }
            self.finish(SyntaxKind::ImportAlias, a);
        }
        if self.continues() && self.peek() == Some(TokenKind::KwExposing) {
            self.bump();
            self.exposing();
        }
        self.finish(SyntaxKind::Import, m);
    }

    /// `infix left|right|non N (op) = name` (`Parse/Declaration.hs` `infix_`), kernel only.
    pub(super) fn infix(&mut self) {
        let m = self.mark();
        self.bump(); // infix
        if [Ctx::Left, Ctx::Right, Ctx::Non].iter().any(|&w| self.at_ctx(w)) && self.continues() {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, "expected `left`, `right` or `non`");
        }
        // `Number.precedence`: a single digit.
        let single_digit = self.peek() == Some(TokenKind::Int)
            && self.toks.sig.get(self.pos).is_some_and(|&t| {
                let (s, e) = self.toks.range(t);
                e - s == 1
            });
        if single_digit && self.continues() {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, "expected a precedence from 0 to 9");
        }
        match self.paren_operator() {
            Some(n) => {
                for _ in 0..n + 2 {
                    self.bump();
                }
            }
            None => self.error(codes::PARSE_ERROR, "expected an operator in parentheses"),
        }
        self.expect(TokenKind::Equals, "`=`");
        if self.peek() == Some(TokenKind::LowerName) && self.continues() {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, "expected the operator's function");
        }
        self.finish(SyntaxKind::InfixDecl, m);
    }

    /// A top-level declaration (`Parse/Declaration.hs` `declaration`): an optional doc comment
    /// (followed by a fresh line), then a type, port or value declaration.
    pub(super) fn decl(&mut self) {
        let m = self.mark();
        if self.peek() == Some(TokenKind::DocComment) {
            self.bump();
            if self.at_end() {
                self.error(codes::PARSE_ERROR, "expected a declaration after this doc comment");
                self.finish(SyntaxKind::Error, m);
                return;
            }
            if self.continues() {
                self.error(
                    codes::PARSE_ERROR,
                    "a declaration must start on a new line after its doc comment",
                );
                self.skip_to_boundary();
                self.finish(SyntaxKind::Error, m);
                return;
            }
        }
        match self.peek() {
            Some(TokenKind::KwType) => self.type_decl(m),
            Some(TokenKind::KwPort) => self.port_decl(m),
            Some(TokenKind::LowerName) => self.value_decl(m),
            _ => {
                let msg = match self.peek() {
                    Some(TokenKind::KwModule) => "the module header must come first",
                    Some(TokenKind::KwImport) => "imports must come before every declaration",
                    Some(TokenKind::DocComment) => {
                        "a doc comment must be followed by its declaration"
                    }
                    _ => "expected a declaration",
                };
                self.error(codes::PARSE_ERROR, msg);
                self.bump();
                while !self.at_boundary() {
                    self.bump();
                }
                self.finish(SyntaxKind::Error, m);
            }
        }
    }

    /// `[name : type] name p … = expr` (`valueDecl`): an annotation must be followed, on a fresh
    /// line, by the definition of the same name (`chompMatchingName`).
    fn value_decl(&mut self, m: super::Mark) {
        let name = self.sym_at(0);
        // `Space.chompAndCheckIndent` runs before the `:`, so a `:` at column 1 is no
        // annotation (and fails as a definition).
        if self.peek_at(1) == Some(TokenKind::Colon) && self.continues_at(1) {
            let a = self.mark();
            self.bump(); // name
            self.bump(); // :
            self.tipe();
            self.finish(SyntaxKind::Annotation, a);
            if self.continues() {
                // Something after the type that does not continue it.
                self.error(codes::PARSE_ERROR, "I got stuck in this type annotation");
                self.skip_to_boundary();
            }
            if self.peek() != Some(TokenKind::LowerName) || self.sym_at(0) != name {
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
            self.pattern_term();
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
    }

    /// `type alias Name a … = type` or `type Name a … = Ctor … | …` (`typeDecl`).
    fn type_decl(&mut self, m: super::Mark) {
        self.bump(); // type
        let alias = self.at_ctx(Ctx::Alias) && self.continues();
        if alias {
            self.bump();
        }
        if self.peek() == Some(TokenKind::UpperName) && self.continues() {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, "expected a type name");
        }
        while self.peek() == Some(TokenKind::LowerName) && self.continues() {
            self.bump();
        }
        self.expect(TokenKind::Equals, "`=` in this type declaration");
        if alias {
            self.tipe();
            self.finish(SyntaxKind::TypeAlias, m);
            return;
        }
        loop {
            self.variant();
            if !self.eat(TokenKind::Bar) {
                break;
            }
        }
        self.finish(SyntaxKind::CustomType, m);
    }

    /// `Ctor t …` (`Parse/Type.hs` `variant`).
    fn variant(&mut self) {
        let m = self.mark();
        if self.peek() == Some(TokenKind::UpperName) && self.continues() {
            self.bump();
            while self.continues() && self.starts_type_term() {
                let before = self.pos;
                self.type_term();
                if self.pos == before {
                    break; // the nesting limit fired: nothing was consumed
                }
            }
        } else {
            self.error(codes::PARSE_ERROR, "expected a constructor name");
            self.missing();
        }
        self.finish(SyntaxKind::Variant, m);
    }

    /// `port name : type` (`portDecl`).
    fn port_decl(&mut self, m: super::Mark) {
        self.bump(); // port
        if self.peek() == Some(TokenKind::LowerName) && self.continues() {
            let span = self.span_at(0);
            // Elm's `categorizeDecls` conses ports onto a list, so `NoPortsInPackage` names
            // the last one.
            self.last_port = Some(span);
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, "expected the port's name");
        }
        if self.expect(TokenKind::Colon, "`:` after the port's name") {
            self.tipe();
        }
        self.finish(SyntaxKind::PortDecl, m);
    }
}
