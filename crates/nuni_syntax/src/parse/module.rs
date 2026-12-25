//! Module structure: the header, imports, infix declarations and top-level declarations
//! (`Parse/Module.hs`, `Parse/Declaration.hs`).

use nuni_base::{Span, codes};

use super::{Ctx, DOT_DOT, Effects, Mark, Parser};
use crate::cst::SyntaxKind;
use crate::lex::TokenKind;
use crate::messages;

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
        let (effects, prefixed): (fn(Span) -> Effects, bool) = match self.peek() {
            Some(TokenKind::KwModule) => (Effects::Plain, false),
            Some(TokenKind::KwPort) => (Effects::Ports, true),
            _ => (Effects::Manager, true),
        };
        self.bump();
        if prefixed && !self.eat(TokenKind::KwModule) {
            self.error(codes::PARSE_ERROR, messages::MISSING_MODULE_KEYWORD);
            self.finish(SyntaxKind::ModuleHeader, m);
            return;
        }
        self.effects = effects(self.span_from(start));
        self.module_name();
        if matches!(self.effects, Effects::Manager(_)) {
            self.effect_manager();
        }
        if self.expect(TokenKind::KwExposing, messages::MISSING_EXPOSING) {
            self.exposing();
        }
        // The first doc comment after the header, on a fresh line, is the module's
        // documentation, even when a documented declaration follows it.
        if self.peek() == Some(TokenKind::DocComment) && self.at_boundary() {
            self.bump();
            if !self.at_end() && self.continues() {
                self.error(codes::PARSE_ERROR, messages::MODULE_DOC_NOT_ALONE);
            }
        }
        self.finish(SyntaxKind::ModuleHeader, m);
    }

    /// A module name: `A` or `A.B.C` (`Var.moduleName`).
    fn module_name(&mut self) {
        let m = self.mark();
        if self.at_upper() {
            self.bump();
            self.finish(SyntaxKind::ModuleName, m);
        } else {
            self.error(codes::PARSE_ERROR, messages::MISSING_MODULE_NAME);
            self.missing();
        }
    }

    /// `where { command = C }`, `{ subscription = S }`, or both in either order (`chompManager`).
    fn effect_manager(&mut self) {
        let m = self.mark();
        if !self.expect(TokenKind::KwWhere, messages::MISSING_EFFECT_WHERE)
            || !self.expect(TokenKind::LBrace, messages::MISSING_EFFECT_BRACE)
        {
            self.finish(SyntaxKind::EffectManager, m);
            return;
        }
        let first = self.manager_field(None);
        if self.eat(TokenKind::Comma) {
            self.manager_field(first);
        }
        self.expect(TokenKind::RBrace, messages::UNCLOSED_EFFECT_MANAGER);
        self.finish(SyntaxKind::EffectManager, m);
    }

    /// `command = C` or `subscription = S`, not the same as `other`. Returns which.
    fn manager_field(&mut self, other: Option<Ctx>) -> Option<Ctx> {
        let m = self.mark();
        let which = [Ctx::Command, Ctx::Subscription]
            .into_iter()
            .find(|&w| Some(w) != other && self.at_ctx(w) && self.continues());
        let Some(w) = which else {
            self.error(codes::PARSE_ERROR, messages::MISSING_EFFECT_FIELD);
            self.missing();
            return None;
        };
        self.bump();
        self.expect(TokenKind::Equals, messages::MISSING_EQUALS);
        self.expect(TokenKind::UpperName, messages::MISSING_TYPE_NAME);
        self.finish(SyntaxKind::ManagerField, m);
        Some(w)
    }

    /// `(..)` or `(item, …)` (`Parse/Module.hs` `exposing`).
    pub(super) fn exposing(&mut self) {
        let m = self.mark();
        if !self.expect(TokenKind::LParen, messages::MISSING_EXPOSING_PAREN) {
            self.finish(SyntaxKind::Exposing, m);
            return;
        }
        if self.at_word(0, DOT_DOT) && self.continues() {
            let all = self.mark();
            self.eat_word(DOT_DOT);
            self.finish(SyntaxKind::ExposeAll, all);
        } else {
            while self.exposed() && self.eat(TokenKind::Comma) {}
        }
        self.expect(TokenKind::RParen, messages::UNCLOSED_EXPOSING);
        self.finish(SyntaxKind::Exposing, m);
    }

    /// One exposed item: `lower`, `(op)`, `Upper` or `Upper(..)` (`chompExposed`, `privacy`).
    fn exposed(&mut self) -> bool {
        let m = self.mark();
        if let Some(n) = self.paren_operator() {
            self.bump_n(n + 2);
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
                    self.expect(TokenKind::RParen, messages::UNCLOSED_EXPOSED_CONSTRUCTORS);
                }
                self.finish(SyntaxKind::ExposedName, m);
                true
            }
            _ => {
                self.error(codes::PARSE_ERROR, messages::MISSING_EXPOSED_NAME);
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
            self.expect(TokenKind::UpperName, messages::MISSING_MODULE_ALIAS);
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
            self.error(codes::PARSE_ERROR, messages::MISSING_ASSOCIATIVITY);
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
            self.error(codes::PARSE_ERROR, messages::MISSING_PRECEDENCE);
        }
        match self.paren_operator() {
            Some(n) => self.bump_n(n + 2),
            None => self.error(codes::PARSE_ERROR, messages::MISSING_INFIX_OPERATOR),
        }
        self.expect(TokenKind::Equals, messages::MISSING_EQUALS);
        if !self.eat(TokenKind::LowerName) {
            self.error(codes::PARSE_ERROR, messages::MISSING_INFIX_FUNCTION);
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
                self.error(codes::PARSE_ERROR, messages::DOC_COMMENT_WITHOUT_DECLARATION);
                self.finish(SyntaxKind::Error, m);
                return;
            }
            if self.continues() {
                self.error(codes::PARSE_ERROR, messages::DECLARATION_ON_DOC_LINE);
                self.skip_to_boundary();
                self.finish(SyntaxKind::Error, m);
                return;
            }
        }
        match self.peek() {
            Some(TokenKind::KwType) => self.type_decl(m),
            Some(TokenKind::KwPort) => self.port_decl(m),
            Some(TokenKind::KwClass) => self.class_decl(m),
            Some(TokenKind::KwInstance) => self.instance_decl(m),
            Some(TokenKind::LowerName) => self.value_decl(m),
            _ => {
                let msg = match self.peek() {
                    Some(TokenKind::KwModule) => messages::MISPLACED_MODULE_HEADER,
                    Some(TokenKind::KwImport) => messages::MISPLACED_IMPORT,
                    Some(TokenKind::DocComment) => messages::STRAY_DOC_COMMENT,
                    _ => messages::MISSING_DECLARATION,
                };
                self.error(codes::PARSE_ERROR, msg);
                self.bump();
                self.bump_to_boundary();
                self.finish(SyntaxKind::Error, m);
            }
        }
    }

    /// `[name : type] name p … = expr` (`valueDecl`): an annotation must be followed, on a fresh
    /// line, by the definition of the same name (`chompMatchingName`).
    fn value_decl(&mut self, m: Mark) {
        let name = self.sym_at(0);
        if self.annotation() {
            if self.continues() {
                // Something after the type that does not continue it.
                self.error(codes::PARSE_ERROR, messages::STUCK_IN_ANNOTATION);
                self.skip_to_boundary();
            }
            if self.peek() != Some(TokenKind::LowerName) || self.sym_at(0) != name {
                self.error(codes::ANNOTATION_NAME_MISMATCH, messages::ANNOTATION_NAME_MISMATCH);
                self.finish(SyntaxKind::ValueDecl, m);
                return;
            }
        }
        self.definition(m);
    }

    /// `name : [ctx =>] type`, if one starts here (the current token is a lower name). The
    /// indentation check runs before the `:` (`Space.chompAndCheckIndent`), so a `:` at column 1 is no
    /// annotation (and fails as a definition). Returns whether there was one.
    pub(super) fn annotation(&mut self) -> bool {
        if self.peek_at(1) != Some(TokenKind::Colon) || !self.continues_at(1) {
            return false;
        }
        let a = self.mark();
        self.bump_n(2); // name :
        self.context();
        self.tipe();
        self.finish(SyntaxKind::Annotation, a);
        true
    }

    /// Whether the current token is the name `name` on a line aligned with the block: an
    /// annotation's definition, in a block.
    pub(super) fn at_definition_of(&self, name: u32) -> bool {
        self.aligned() && self.peek() == Some(TokenKind::LowerName) && self.sym_at(0) == name
    }

    /// The rest of a definition after its annotation: the name, the parameters, `=` and the
    /// body, closed as a `ValueDecl` begun at `m` (Elm's `definition`, the same at the top
    /// level and in `let`).
    pub(super) fn definition(&mut self, m: Mark) {
        self.bump(); // the defined name
        self.repeat(Self::starts_pattern_term, Self::param);
        if self.expect(TokenKind::Equals, messages::MISSING_DEFINITION_EQUALS) {
            self.expr();
        }
        self.finish(SyntaxKind::ValueDecl, m);
    }

    /// `type alias Name a … = type` or `type Name a … = Ctor … | … [deriving (…)]`
    /// (`grammar.decl.type`).
    fn type_decl(&mut self, m: Mark) {
        self.bump(); // type
        let alias = self.at_ctx(Ctx::Alias) && self.continues();
        if alias {
            self.bump();
        }
        if !self.eat(TokenKind::UpperName) {
            self.error(codes::PARSE_ERROR, messages::MISSING_TYPE_NAME);
        }
        while self.eat(TokenKind::LowerName) {}
        self.expect(TokenKind::Equals, messages::MISSING_TYPE_EQUALS);
        if alias {
            self.tipe();
            self.finish(SyntaxKind::TypeAlias, m);
            return;
        }
        self.variant();
        while self.eat(TokenKind::Bar) {
            self.variant();
        }
        if self.peek() == Some(TokenKind::KwDeriving) && self.continues() {
            self.deriving();
        }
        self.finish(SyntaxKind::CustomType, m);
    }

    /// `deriving (Class, …)`, ending a custom type (`grammar.decl.deriving`).
    fn deriving(&mut self) {
        let m = self.mark();
        self.bump(); // deriving
        if self.expect(TokenKind::LParen, messages::MISSING_DERIVING_PAREN) {
            self.comma_list(Self::derived_class);
            self.expect(TokenKind::RParen, messages::UNCLOSED_DERIVING);
        }
        self.finish(SyntaxKind::Deriving, m);
    }

    /// A class name in a deriving clause.
    fn derived_class(&mut self) {
        if self.at_upper() {
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, messages::MISSING_CLASS_NAME);
        }
    }

    /// `Ctor t …` (`Parse/Type.hs` `variant`).
    fn variant(&mut self) {
        let m = self.mark();
        if self.expect(TokenKind::UpperName, messages::MISSING_CONSTRUCTOR_NAME) {
            self.repeat(Self::starts_type_term, Self::type_term);
        }
        self.finish(SyntaxKind::Variant, m);
    }

    /// `class [ctx =>] Name var [where methods]` (`grammar.decl.class`).
    fn class_decl(&mut self, m: Mark) {
        self.bump(); // class
        self.context();
        if !self.eat(TokenKind::UpperName) {
            self.error(codes::PARSE_ERROR, messages::MISSING_CLASS_NAME);
        }
        if !self.eat(TokenKind::LowerName) {
            self.error(codes::PARSE_ERROR, messages::MISSING_CLASS_VARIABLE);
        }
        self.where_body(Self::class_method, messages::EMPTY_CLASS);
        self.finish(SyntaxKind::ClassDecl, m);
    }

    /// A class method: its annotation, then, on an aligned line, its default definition if it
    /// has one (a `ValueDecl` holding the annotation).
    fn class_method(&mut self) {
        let m = self.mark();
        let name = self.sym_at(0);
        if !self.starts_definition() {
            self.absent(messages::MISSING_METHOD);
        } else if !self.annotation() {
            self.error(codes::PARSE_ERROR, messages::METHOD_WITHOUT_ANNOTATION);
            self.definition(m);
        } else if self.at_definition_of(name) {
            self.definition(m);
        }
    }

    /// `instance [ctx =>] Class type [where definitions]` (`grammar.decl.instance`).
    fn instance_decl(&mut self, m: Mark) {
        self.bump(); // instance
        self.context();
        self.constraint();
        self.where_body(Self::instance_method, messages::EMPTY_INSTANCE);
        self.finish(SyntaxKind::InstanceDecl, m);
    }

    /// An instance method: a definition, without an annotation (the class gives its type).
    fn instance_method(&mut self) {
        let m = self.mark();
        if !self.starts_definition() {
            self.absent(messages::MISSING_DEFINITION);
            return;
        }
        let (at, name) = (self.pos, self.sym_at(0));
        if self.annotation() {
            self.error_at(codes::PARSE_ERROR, at, messages::ANNOTATED_INSTANCE_METHOD);
            if !self.at_definition_of(name) {
                self.finish(SyntaxKind::ValueDecl, m);
                return;
            }
        }
        self.definition(m);
    }

    /// `where` and a block of `one` (`layout.block`), if `where` is next: a class's or an
    /// instance's body, which leaves out `where` when it is empty (`empty`, reported after a
    /// `where` that nothing follows).
    fn where_body(&mut self, one: fn(&mut Self), empty: messages::Message) {
        if self.eat(TokenKind::KwWhere) {
            self.aligned_block(one, Self::starts_definition, empty);
        }
    }

    /// Whether a definition (or an annotation) starts here: a lower name.
    fn starts_definition(&self) -> bool {
        self.peek() == Some(TokenKind::LowerName)
    }

    /// `port name : type` (`portDecl`).
    fn port_decl(&mut self, m: Mark) {
        self.bump(); // port
        if self.peek() == Some(TokenKind::LowerName) && self.continues() {
            let span = self.span_at(0);
            // Elm's `categorizeDecls` conses ports onto a list, so `NoPortsInPackage` names
            // the last one.
            self.last_port = Some(span);
            self.bump();
        } else {
            self.error(codes::PARSE_ERROR, messages::MISSING_PORT_NAME);
        }
        if self.expect(TokenKind::Colon, messages::MISSING_PORT_COLON) {
            self.tipe();
        }
        self.finish(SyntaxKind::PortDecl, m);
    }
}
