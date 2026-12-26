//! The wording of every lexical and syntax diagnostic, one item per problem. The lexer and the
//! parser report only these: [`Message`] can be made nowhere else, so no text reaches a
//! diagnostic except through this list.

use crate::lex::TokenKind;

/// A diagnostic's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Message(&'static str);

impl Message {
    /// The text.
    pub(crate) fn text(self) -> &'static str {
        self.0
    }
}

/// What to say in place of `message` for the token found there, if more is known: a reserved word
/// where a name could stand, or what other languages write.
pub(crate) fn instead(message: Message, found: TokenKind) -> Option<Message> {
    use TokenKind::*;
    if [MISSING_EXPRESSION, MISSING_OPERAND].contains(&message) && found == Bang {
        return Some(Message("there is no `!`: `not x` turns a `Bool` around"));
    }
    if message == MISSING_DECLARATION && found == KwDeriving {
        return Some(Message("`deriving` belongs to the `type` before it: indent it"));
    }
    if message == STUCK_IN_DECLARATION && found == KwDeriving {
        return Some(Message("`deriving` follows the constructors of a `type`; a `type alias` needs none, as a record has the classes that its fields have"));
    }
    let names = [
        MISSING_EXPOSED_NAME,
        MISSING_DECLARATION,
        MISSING_DEFINITION_EQUALS,
        MISSING_FIELD_NAME,
        MISSING_PATTERN,
        MISSING_ALIAS_NAME,
        MISSING_ACCESSOR_FIELD,
        MISSING_LAMBDA_PATTERN,
        EMPTY_LET,
        MISSING_DEFINITION,
    ];
    if !names.contains(&message) {
        return None;
    }
    Some(match found {
        KwModule => Message("`module` is a word of the language, so it cannot be a name; `module_` can be one"),
        KwExposing => Message("`exposing` is a word of the language, so it cannot be a name; `exposing_` can be one"),
        KwImport => Message("`import` is a word of the language, so it cannot be a name; `import_` can be one"),
        KwAs => Message("`as` is a word of the language, so it cannot be a name; `as_` can be one"),
        KwOf => Message("`of` is a word of the language, so it cannot be a name; `of_` can be one"),
        KwType => Message("`type` is a word of the language, so it cannot be a name; `type_` can be one"),
        KwPort => Message("`port` is a word of the language, so it cannot be a name; `port_` can be one"),
        KwWhere => Message("`where` is a word of the language, so it cannot be a name; `where_` can be one"),
        KwClass => Message("`class` is a word of the language, so it cannot be a name; `class_` can be one"),
        KwInstance => Message("`instance` is a word of the language, so it cannot be a name; `instance_` can be one"),
        KwDeriving => Message("`deriving` is a word of the language, so it cannot be a name; `deriving_` can be one"),
        KwDo => Message("`do` is a word of the language, so it cannot be a name; `do_` can be one"),
        _ => return None,
    })
}

/// A file of 4 GiB or more ([`TooLarge`](crate::TooLarge); the driver reports it).
pub(crate) const FILE_TOO_LARGE: Message = Message("source files must be smaller than 4 GiB");

/// The nesting limit's message; it names [`MAX_DEPTH`](crate::MAX_DEPTH) (checked below).
pub(crate) const NESTED_TOO_DEEP: Message = Message("this is nested more than 512 levels deep");

// Lexical problems.
pub(crate) const TAB: Message = Message("tab characters are not allowed; use spaces");
pub(crate) const UNCLOSED_GLSL: Message = Message("this GLSL block is never closed with |]");
pub(crate) const UNDERSCORE_NAME: Message = Message("names cannot start with `_`");
pub(crate) const INVALID_CHARACTER: Message = Message("this character cannot appear here");
pub(crate) const MISSING_NAME_AFTER_DOT: Message = Message("expected a name after this dot");
pub(crate) const UNCLOSED_BLOCK_COMMENT: Message =
    Message("this block comment is never closed with -}");
pub(crate) const NUMBER_RUNS_INTO_NAME: Message = Message("a number cannot run into a name");
pub(crate) const MISSING_HEX_DIGITS: Message = Message("expected hexadecimal digits after 0x");
pub(crate) const HEX_TOO_LARGE: Message = Message("this hexadecimal number is too large");
pub(crate) const LEADING_ZERO: Message = Message("a number cannot start with a leading zero");
pub(crate) const MISSING_FRACTION_DIGIT: Message = Message("expected a digit after the dot");
pub(crate) const MISSING_EXPONENT_DIGITS: Message = Message("expected digits in this exponent");
pub(crate) const MISSING_UNICODE_BRACE: Message = Message("expected `{` after \\u");
pub(crate) const BAD_UNICODE_ESCAPE: Message =
    Message("a unicode escape is \\u{XXXX}, 4 to 6 hex digits");
pub(crate) const UNKNOWN_ESCAPE: Message =
    Message("unknown escape; use \\n \\r \\t \\\" \\' \\\\ or \\u{XXXX}");
pub(crate) const UNCLOSED_STRING: Message = Message("this string is never closed");
pub(crate) const UNCLOSED_CHAR: Message = Message("this character literal is never closed");
pub(crate) const CHAR_NOT_ONE: Message = Message("a character literal holds exactly one character");
pub(crate) const NOT_UTF8: Message =
    Message("source files must be UTF-8; this byte sequence is not");

// The file: header, imports, infix declarations and the order of items.
pub(crate) const DECLARATION_INDENTED: Message =
    Message("declarations must start at the left edge (column 1)");
pub(crate) const STUCK_IN_DECLARATION: Message =
    Message("I got stuck here: this does not continue the declaration");
pub(crate) const NO_DECLARATIONS: Message = Message("expected a declaration, such as `x = 1`");
pub(crate) const MISSING_MODULE_KEYWORD: Message = Message("expected `module`");
pub(crate) const MISSING_MODULE_NAME: Message = Message("expected a module name");
pub(crate) const MISSING_EXPOSING: Message = Message("expected `exposing` after the module name");
pub(crate) const MODULE_DOC_NOT_ALONE: Message =
    Message("the module doc comment must be followed by a new line");
pub(crate) const MISSING_EFFECT_WHERE: Message =
    Message("expected `where` in an effect module header");
pub(crate) const MISSING_EFFECT_BRACE: Message = Message("expected `{` after `where`");
pub(crate) const UNCLOSED_EFFECT_MANAGER: Message =
    Message("expected `}` to close the effect manager");
pub(crate) const MISSING_EFFECT_FIELD: Message =
    Message("expected `command = …` or `subscription = …`");
pub(crate) const MISSING_EXPOSING_PAREN: Message =
    Message("expected `(` to start the exposing list");
pub(crate) const UNCLOSED_EXPOSING: Message = Message("expected `)` to close the exposing list");
pub(crate) const UNCLOSED_EXPOSED_CONSTRUCTORS: Message = Message("expected `)` after `(..`");
pub(crate) const MISSING_EXPOSED_NAME: Message = Message("expected a name in the exposing list");
pub(crate) const MISSING_MODULE_ALIAS: Message = Message("expected a module alias after `as`");
pub(crate) const MISSING_ASSOCIATIVITY: Message = Message("expected `left`, `right` or `non`");
pub(crate) const MISSING_PRECEDENCE: Message = Message("expected a precedence from 0 to 9");
pub(crate) const MISSING_INFIX_OPERATOR: Message = Message("expected an operator in parentheses");
pub(crate) const MISSING_INFIX_FUNCTION: Message = Message("expected the operator's function");
pub(crate) const MISPLACED_MODULE_HEADER: Message = Message("the module header must come first");
pub(crate) const MISPLACED_IMPORT: Message = Message("imports must come before every declaration");
pub(crate) const STRAY_DOC_COMMENT: Message =
    Message("a doc comment must be followed by its declaration");
pub(crate) const DOC_COMMENT_WITHOUT_DECLARATION: Message =
    Message("expected a declaration after this doc comment");
pub(crate) const DECLARATION_ON_DOC_LINE: Message =
    Message("a declaration must start on a new line after its doc comment");
pub(crate) const MISSING_DECLARATION: Message = Message("expected a declaration");

// Declarations.
pub(crate) const MISSING_DEFINITION_EQUALS: Message = Message("expected `=` in this definition");
pub(crate) const MISSING_EQUALS: Message = Message("expected `=`");
pub(crate) const STUCK_IN_ANNOTATION: Message = Message("I got stuck in this type annotation");
pub(crate) const ANNOTATION_NAME_MISMATCH: Message =
    Message("a type annotation must be followed by the definition of the same name");
pub(crate) const MISSING_TYPE_NAME: Message = Message("expected a type name");
pub(crate) const MISSING_TYPE_EQUALS: Message = Message("expected `=` in this type declaration");
pub(crate) const MISSING_CONSTRUCTOR_NAME: Message = Message("expected a constructor name");
pub(crate) const MISSING_PORT_NAME: Message = Message("expected the port's name");
pub(crate) const MISSING_PORT_COLON: Message = Message("expected `:` after the port's name");

// Elm's `checkEffects`: where ports and effect modules are allowed.
pub(crate) const PORT_IN_PACKAGE: Message = Message("packages cannot declare ports");
pub(crate) const PORT_OUTSIDE_PORT_MODULE: Message =
    Message("only a `port module` can declare ports");
pub(crate) const PORT_MODULE_IN_PACKAGE: Message = Message("packages cannot have port modules");
pub(crate) const PORT_MODULE_WITHOUT_PORTS: Message =
    Message("this `port module` declares no ports: `main` is a `Task`, and a `module` is all there is");
pub(crate) const EFFECT_MODULE_OUTSIDE_KERNEL: Message =
    Message("effect modules are allowed only in elm and elm-explorations packages");
pub(crate) const PORT_IN_EFFECT_MODULE: Message = Message("an effect module cannot declare ports");

// Types.
pub(crate) const MISSING_TYPE: Message = Message("expected a type");
pub(crate) const MISSING_FIELD_COLON: Message = Message("expected `:` after the field name");
pub(crate) const UNCLOSED_RECORD_TYPE: Message = Message("expected `}` to close the record type");
pub(crate) const MISSING_FIELD_NAME: Message = Message("expected a field name");
pub(crate) const UNCLOSED_PAREN: Message = Message("expected `)`");

// Classes, instances and contexts.
pub(crate) const MISSING_CLASS_NAME: Message = Message("expected a class name, such as `Eq`");
pub(crate) const MISSING_CLASS_VARIABLE: Message =
    Message("expected the class's type variable, such as `a`");
pub(crate) const EMPTY_CLASS: Message =
    Message("expected a method after `where`; a class without methods leaves out `where`");
pub(crate) const EMPTY_INSTANCE: Message = Message(
    "expected a definition after `where`; an instance that defines nothing leaves out `where`",
);
pub(crate) const MISSING_METHOD: Message =
    Message("expected a method: its type annotation, such as `eq : a -> a -> Bool`");
pub(crate) const METHOD_WITHOUT_ANNOTATION: Message =
    Message("a class method starts with its type annotation; a default definition follows it");
pub(crate) const ANNOTATED_INSTANCE_METHOD: Message =
    Message("an instance method has no type annotation: its type comes from the class");
pub(crate) const MISSING_DERIVING_PAREN: Message =
    Message("expected `(` and the derived classes: `deriving (Ord)`");
pub(crate) const UNCLOSED_DERIVING: Message = Message("expected `)` to close the derived classes");
pub(crate) const MISSING_FAT_ARROW: Message = Message("expected `=>` after the constraint");
pub(crate) const ONE_CONSTRAINT_IN_PARENS: Message =
    Message("a single constraint is written without parentheses: `Eq a =>`");

// Patterns.
pub(crate) const MISSING_PATTERN: Message = Message("expected a pattern");
pub(crate) const MISSING_ALIAS_NAME: Message = Message("expected a name after `as`");
pub(crate) const FLOAT_PATTERN: Message = Message("a float cannot be a pattern");
pub(crate) const UNCLOSED_LIST_PATTERN: Message = Message("expected `]` to close the list pattern");
pub(crate) const UNCLOSED_RECORD_PATTERN: Message =
    Message("expected `}` to close the record pattern");

// Expressions.
pub(crate) const MISSING_EXPRESSION: Message = Message("expected an expression");
pub(crate) const MISSING_NEGATED_TERM: Message = Message("expected a term right after this `-`");
pub(crate) const MISSING_OPERAND: Message = Message("expected an expression after this operator");
pub(crate) const GLSL_UNSUPPORTED: Message = Message("GLSL is not supported");
pub(crate) const MISSING_ACCESSOR_FIELD: Message =
    Message("expected a field name right after this `.`");
pub(crate) const MISSING_PARENTHESIZED: Message = Message("expected an expression after `(`");
pub(crate) const UNCLOSED_OPERATOR_REF: Message = Message("expected `)` right after this operator");
pub(crate) const UNCLOSED_LIST: Message = Message("expected `]` to close the list");
pub(crate) const MISSING_FIELD_EQUALS: Message = Message("expected `=` after the field name");
pub(crate) const UNCLOSED_RECORD: Message = Message("expected `}` to close the record");
pub(crate) const MISSING_LAMBDA_PATTERN: Message = Message("expected a pattern after `\\`");
pub(crate) const MISSING_LAMBDA_ARROW: Message = Message("expected `->` in this lambda");
pub(crate) const MISSING_THEN: Message = Message("expected `then`");
pub(crate) const MISSING_ELSE: Message =
    Message("expected `else`, which every `if` has; a step that does nothing is `Task.succeed ()`");
pub(crate) const MISSING_OF: Message = Message("expected `of`");
pub(crate) const MISSING_CASE_PATTERN: Message = Message("expected a pattern after `of`");
pub(crate) const MISSING_BRANCH_ARROW: Message = Message("expected `->` after this pattern");
pub(crate) const EMPTY_LET: Message = Message("expected a definition after `let`");
pub(crate) const MISSING_IN: Message = Message(
    "expected `in` after the `let` definitions; each definition starts in the same column as the first",
);
pub(crate) const MISSING_DESTRUCTURE_EQUALS: Message = Message("expected `=` after this pattern");
pub(crate) const EMPTY_DO: Message =
    Message("expected a line of this `do`, indented more than what the `do` is in");
pub(crate) const NO_LAST_STEP: Message =
    Message("the last line of a `do` is its value: expected an expression after this one");
pub(crate) const MISSING_BIND_ARROW: Message = Message("expected `<-` after this pattern");
pub(crate) const MISSING_STEP: Message = Message("expected a step after `<-`");
pub(crate) const DEFINITION_IN_DO: Message = Message(
    "a definition in a `do` stands under a `let`; `pattern <- step` names what a step finds",
);
pub(crate) const MISSING_DEFINITION: Message = Message("expected a definition");

#[cfg(test)]
mod tests {
    #[test]
    fn the_nesting_message_names_the_limit() {
        let want = format!("this is nested more than {} levels deep", crate::MAX_DEPTH);
        assert_eq!(super::NESTED_TOO_DEEP.text(), want);
    }
}
