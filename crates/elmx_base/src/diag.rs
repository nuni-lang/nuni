//! Diagnostics: what every phase reports, and the phase order verdicts are built on.
//!
//! The phase order is the order in which Elm 0.19.1 *evaluates* its checks, each one
//! short-circuiting the next (`compiler/src/Compile.hs:44-45`): syntax, imports,
//! canonicalization (names), type checking, pattern exhaustiveness ("nitpick"), and the
//! `main` checks done during optimization. A module's verdict is derived from the earliest
//! phase that reported an error (see `elmx_driver`), so this order is load-bearing for parity.

use crate::Span;

/// A checking phase, totally ordered by evaluation order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Phase {
    /// Lexing, layout and parsing.
    Syntax,
    /// Resolving `import` declarations against package scopes.
    Imports,
    /// Canonicalization: name resolution, operator precedence, definition order.
    Names,
    /// Type inference.
    Types,
    /// Pattern-match exhaustiveness and redundancy.
    Patterns,
    /// The Elm-compatibility checks on `main`.
    Main,
    /// elmx's backend (lowering, monomorphization, C): not an Elm phase, so it is not in
    /// [`Phase::ALL`] (the frontend's `--through`, parity records and the bank's spread).
    Backend,
}

impl Phase {
    /// Every phase, in order.
    pub const ALL: [Phase; 6] =
        [Phase::Syntax, Phase::Imports, Phase::Names, Phase::Types, Phase::Patterns, Phase::Main];

    /// The lowercase name used in parity records, conformance headers and `check`'s output.
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Syntax => "syntax",
            Phase::Imports => "imports",
            Phase::Names => "names",
            Phase::Types => "types",
            Phase::Patterns => "patterns",
            Phase::Main => "main",
            Phase::Backend => "backend",
        }
    }

    /// Parses [`Phase::as_str`] output.
    pub fn parse(s: &str) -> Option<Phase> {
        Phase::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

/// What kind of outcome a diagnostic records.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DiagKind {
    /// An error in the program.
    Error,
    /// A resource limit fired (nesting depth, type depth, inference work). Not a verdict on
    /// the program: the module's verdict becomes `Limit`.
    Limit,
    /// An internal compiler error, such as a caught panic. Always a elmx bug.
    Internal,
    /// Why the import graph decided a module's verdict (an import cycle, a failed import).
    /// It decides nothing: no verdict, first-error or exit rule counts it.
    Note,
}

/// A stable diagnostic code. The numeric value is part of the spec's diagnostics appendix
/// and never changes meaning; ranges are grouped by phase.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DiagCode(pub u16);

/// The registry of diagnostic codes.
pub mod codes {
    use super::DiagCode;

    // 1xxx — syntax.
    /// A token sequence that does not parse.
    pub const PARSE_ERROR: DiagCode = DiagCode(1001);
    /// A tab character outside comments and literals.
    pub const TAB: DiagCode = DiagCode(1002);
    /// A type annotation not followed by a definition of the same name.
    pub const ANNOTATION_NAME_MISMATCH: DiagCode = DiagCode(1003);
    /// A block comment with no closing `-}`.
    pub const UNTERMINATED_COMMENT: DiagCode = DiagCode(1004);
    /// A string or char literal with no closing quote.
    pub const UNTERMINATED_LITERAL: DiagCode = DiagCode(1005);
    /// A byte sequence that is not part of any token.
    pub const INVALID_CHARACTER: DiagCode = DiagCode(1006);
    /// A construct outside the grammar elmx currently implements.
    pub const UNSUPPORTED_SYNTAX: DiagCode = DiagCode(1007);
    /// A module header whose name does not match the file's path.
    pub const MODULE_NAME_MISMATCH: DiagCode = DiagCode(1008);
    /// A declaration that does not start at column 1.
    pub const DECLARATION_INDENTED: DiagCode = DiagCode(1009);
    /// A module in a source directory with no `module` header (Elm: MODULE NAME MISSING).
    pub const MODULE_NAME_MISSING: DiagCode = DiagCode(1010);
    /// A malformed name: `_x`, `.if`, or a dot after an upper name with no name after it.
    pub const BAD_NAME: DiagCode = DiagCode(1011);
    /// A malformed number literal (`Parse/Number.hs`).
    pub const BAD_NUMBER: DiagCode = DiagCode(1012);
    /// An unknown or malformed escape in a string or char literal.
    pub const BAD_ESCAPE: DiagCode = DiagCode(1013);
    /// A char literal that does not hold exactly one character.
    pub const BAD_CHAR: DiagCode = DiagCode(1014);
    /// A port in a module that is not a `port module` (or in an effect module).
    pub const UNEXPECTED_PORT: DiagCode = DiagCode(1015);
    /// A `port module` that declares no ports.
    pub const NO_PORTS: DiagCode = DiagCode(1016);
    /// A port or a `port module` in a package.
    pub const PORTS_IN_PACKAGE: DiagCode = DiagCode(1017);
    /// An `effect module` outside the elm and elm-explorations packages.
    pub const EFFECT_OUTSIDE_KERNEL: DiagCode = DiagCode(1018);
    /// A source file that is not valid UTF-8 (Elm refuses to read it).
    pub const NOT_UTF8: DiagCode = DiagCode(1019);

    // 2xxx — imports (`builder/src/Build.hs:268-309`).
    /// An import of a module that no source directory, direct dependency or kernel file has.
    pub const IMPORT_NOT_FOUND: DiagCode = DiagCode(2001);
    /// An import of a name that is both a local module and a dependency's exposed module.
    pub const IMPORT_AMBIGUOUS: DiagCode = DiagCode(2002);
    /// An import of a module that several source directories define.
    pub const IMPORT_AMBIGUOUS_LOCAL: DiagCode = DiagCode(2003);
    /// An import of a module that several direct dependencies expose.
    pub const IMPORT_AMBIGUOUS_FOREIGN: DiagCode = DiagCode(2004);
    /// A note: this module is a member of an import cycle, through this import.
    pub const IMPORT_CYCLE: DiagCode = DiagCode(2005);
    /// A note: this module is not checked because this import's module has problems.
    pub const BLOCKED_BY: DiagCode = DiagCode(2006);

    // 3xxx — names.
    /// A variable that is not bound.
    pub const UNBOUND_VARIABLE: DiagCode = DiagCode(3001);
    /// A binder that shadows another name in scope.
    pub const SHADOWING: DiagCode = DiagCode(3002);
    /// The same name bound twice in one pattern list.
    pub const DUPLICATE_PARAMETER: DiagCode = DiagCode(3003);
    /// A cycle of definitions that would evaluate forever.
    pub const CYCLIC_VALUE: DiagCode = DiagCode(3004);
    /// Two top-level definitions with the same name.
    pub const NAME_CLASH: DiagCode = DiagCode(3005);
    /// An `exposing` entry with no matching definition.
    pub const EXPORT_NOT_FOUND: DiagCode = DiagCode(3006);
    /// An `exposing` entry listed twice.
    pub const EXPORT_DUPLICATE: DiagCode = DiagCode(3007);
    /// A type name that is not defined.
    pub const UNKNOWN_TYPE: DiagCode = DiagCode(3008);
    /// An import's `exposing` entry its module does not expose.
    pub const IMPORT_EXPOSING_NOT_FOUND: DiagCode = DiagCode(3010);
    /// An import exposing a constructor as if it were a type.
    pub const IMPORT_CTOR_BY_NAME: DiagCode = DiagCode(3011);
    /// `import M exposing (Alias(..))`.
    pub const IMPORT_OPEN_ALIAS: DiagCode = DiagCode(3012);
    /// A name that means several imported items.
    pub const AMBIGUOUS_NAME: DiagCode = DiagCode(3013);
    /// Two types of one module with the same name.
    pub const DUPLICATE_TYPE: DiagCode = DiagCode(3014);
    /// Two constructors of one module with the same name.
    pub const DUPLICATE_CTOR: DiagCode = DiagCode(3015);
    /// A type applied to the wrong number of arguments.
    pub const TYPE_ARITY: DiagCode = DiagCode(3016);
    /// A union using a type variable it does not declare.
    pub const UNBOUND_TYPE_VARIABLE: DiagCode = DiagCode(3017);
    /// An alias whose type variables differ from its parameters.
    pub const ALIAS_TYPE_VARIABLES: DiagCode = DiagCode(3018);
    /// A type parameter declared twice.
    pub const DUPLICATE_TYPE_PARAM: DiagCode = DiagCode(3019);
    /// Type aliases that refer to themselves.
    pub const RECURSIVE_ALIAS: DiagCode = DiagCode(3020);
    /// A record type with a field twice.
    pub const DUPLICATE_FIELD: DiagCode = DiagCode(3021);
    /// A tuple type of more than three parts.
    pub const TUPLE_TOO_LARGE: DiagCode = DiagCode(3022);
    /// A port whose type is not allowed.
    pub const BAD_PORT: DiagCode = DiagCode(3023);
    /// An effect manager missing its types or functions.
    pub const EFFECT_PROBLEM: DiagCode = DiagCode(3024);
    /// `exposing (Alias(..))` in a module header.
    pub const EXPORT_OPEN_ALIAS: DiagCode = DiagCode(3025);
    /// A constructor that is not defined.
    pub const UNKNOWN_CTOR: DiagCode = DiagCode(3026);
    /// An operator that is not in scope.
    pub const UNKNOWN_OPERATOR: DiagCode = DiagCode(3027);
    /// A constructor pattern with the wrong number of arguments.
    pub const PATTERN_ARITY: DiagCode = DiagCode(3028);
    /// A record alias's constructor used as a pattern.
    pub const PATTERN_RECORD_CTOR: DiagCode = DiagCode(3029);
    /// An annotation with fewer arrows than its definition's parameters.
    pub const ANNOTATION_TOO_SHORT: DiagCode = DiagCode(3030);
    /// Operators of equal precedence that cannot be grouped.
    pub const INFIX_CONFLICT: DiagCode = DiagCode(3031);
    /// A fetched package that uses `Debug`.
    pub const DEBUG_IN_PACKAGE: DiagCode = DiagCode(3032);
    /// Import exposing `Class(..)` for a class whose methods its module keeps to itself.
    pub const IMPORT_CLOSED_CLASS: DiagCode = DiagCode(3034);
    /// A class name that is not defined.
    pub const UNKNOWN_CLASS: DiagCode = DiagCode(3037);
    /// A constraint on a type that is not a variable its context may constrain.
    pub const CONTEXT_VARIABLE: DiagCode = DiagCode(3038);
    /// A method whose type does not mention its class's variable, or whose context
    /// constrains it.
    pub const CLASS_VARIABLE: DiagCode = DiagCode(3039);
    /// A method named alone in an `exposing` list.
    pub const METHOD_BY_NAME: DiagCode = DiagCode(3040);
    /// An instance defining a name that is not a method of its class.
    pub const NOT_A_METHOD: DiagCode = DiagCode(3041);
    /// An instance without a method that has no default.
    pub const MISSING_METHOD: DiagCode = DiagCode(3042);
    /// An instance defining a method twice.
    pub const DUPLICATE_METHOD: DiagCode = DiagCode(3043);
    /// An instance head other than a type constructor applied to distinct type variables.
    pub const INSTANCE_HEAD: DiagCode = DiagCode(3044);
    /// An instance in neither its class's module nor its type's.
    pub const ORPHAN_INSTANCE: DiagCode = DiagCode(3045);
    /// A second instance of one class for one type constructor.
    pub const DUPLICATE_INSTANCE: DiagCode = DiagCode(3046);
    /// A class that is its own superclass, directly or not.
    pub const SUPERCLASS_CYCLE: DiagCode = DiagCode(3047);

    // 4xxx — types.
    /// Two types that do not unify.
    pub const TYPE_MISMATCH: DiagCode = DiagCode(4001);
    /// A type that would have to contain itself.
    pub const INFINITE_TYPE: DiagCode = DiagCode(4002);
    /// A `let` annotation's type variable that stands for a type from outside the
    /// definition (more general than the definition is; Elm crashes, `Solve.hs` `isGeneric`).
    pub const ESCAPED_TYPE_VARIABLE: DiagCode = DiagCode(4003);
    /// A record extension filled with a type that is not a record (`E Int` for
    /// `type alias E r = { r | x : Int }`; Elm crashes, `Type/Type.hs:413`).
    pub const BAD_EXTENSION: DiagCode = DiagCode(4004);
    /// An effect manager's `cmdMap` or `subMap` that does not work for any `a` and `b` (Elm
    /// crashes, `Type/Solve.hs` `isGeneric`).
    pub const EFFECT_MAP_NOT_POLYMORPHIC: DiagCode = DiagCode(4005);
    /// A class predicate on a type no instance covers: a type constructor without one, a
    /// function, a record, a tuple or `()`.
    pub const NO_INSTANCE: DiagCode = DiagCode(4007);
    /// A class predicate on an annotation's variable that its context does not entail.
    pub const MISSING_CONTEXT: DiagCode = DiagCode(4008);
    /// A class predicate on a type variable nothing fixes.
    pub const AMBIGUOUS_TYPE: DiagCode = DiagCode(4009);
    /// An instance without an instance of a superclass at its head, or whose context does not
    /// entail that instance's.
    pub const SUPERCLASS_INSTANCE: DiagCode = DiagCode(4010);
    /// A type of one kind where another is needed: a type applied to arguments it does not
    /// take or missing some, a class on a variable or an instance head of another kind.
    pub const KIND_MISMATCH: DiagCode = DiagCode(4011);
    /// A deriving clause naming a class that cannot be derived, or whose instance would need a
    /// predicate on something other than one of the type's parameters.
    pub const BAD_DERIVING: DiagCode = DiagCode(4012);

    // 5xxx — patterns.
    /// A `case` branch no value reaches.
    pub const REDUNDANT_PATTERN: DiagCode = DiagCode(5001);
    /// A `case` without branches for every value.
    pub const MISSING_PATTERNS: DiagCode = DiagCode(5002);
    /// A function's, lambda's or `let` destructuring's pattern that does not match every
    /// value.
    pub const UNSAFE_PATTERN: DiagCode = DiagCode(5003);

    // 6xxx — `main`.
    /// A `main` that is neither a `VirtualDom.Node` nor a `Platform.Program`.
    pub const BAD_MAIN_TYPE: DiagCode = DiagCode(6001);
    /// A `Platform.Program` whose flags JSON cannot carry.
    pub const BAD_FLAGS: DiagCode = DiagCode(6002);
    /// A `main` in a recursive group.
    pub const BAD_MAIN: DiagCode = DiagCode(6003);

    // 8xxx — the backend (`docs/backend.md`), reported only for what a root reaches.
    /// A construct the backend does not support yet, or an erroneous expression of a trusted
    /// dependency.
    pub const UNSUPPORTED: DiagCode = DiagCode(8001);
    /// A kernel function at a type the backend has no case for.
    pub const UNRESOLVED: DiagCode = DiagCode(8002);
    /// The entry rule: the module built defines `main`, a `String`.
    pub const ENTRY: DiagCode = DiagCode(8003);
    /// A use that needs a copy at a type that grows each time round a cycle of uses: one copy
    /// for every size of the type.
    pub const GROWING_TYPE: DiagCode = DiagCode(8005);

    // 9xxx — limits and internal errors.
    /// Syntactic nesting deeper than the limit.
    pub const NESTING_LIMIT: DiagCode = DiagCode(9001);
    /// A type term deeper than the limit.
    pub const TYPE_DEPTH_LIMIT: DiagCode = DiagCode(9002);
    /// Inference work beyond the budget.
    pub const WORK_LIMIT: DiagCode = DiagCode(9003);
    /// A source file of 4 GiB or more (offsets are 32-bit).
    pub const FILE_TOO_LARGE: DiagCode = DiagCode(9004);
    /// Monomorphization past its work budget.
    pub const INSTANCE_LIMIT: DiagCode = DiagCode(9005);
    /// A heap object past its header's widths: a union with fields and more than 256
    /// constructors, or a constructor or closure with more than 255 pointer-like fields.
    pub const HEADER_LIMIT: DiagCode = DiagCode(9006);
    /// An internal compiler error.
    pub const INTERNAL: DiagCode = DiagCode(9900);
}

/// One reported problem.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    /// Error, limit, internal error or note.
    pub kind: DiagKind,
    /// The phase that was running when the diagnostic was raised.
    pub phase: Phase,
    /// The stable code.
    pub code: DiagCode,
    /// The main location.
    pub primary: Span,
    /// Secondary locations with their own short messages.
    pub labels: Vec<(Span, String)>,
    /// The problem in one line.
    pub message: String,
    /// The problem at length, where a line does not say it all.
    pub explained: Option<Box<Explained>>,
    /// Changes that may solve it, the likeliest first.
    pub fixes: Vec<Fix>,
}

/// A problem at length: what is wrong, said above the source, and why, below it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Explained {
    /// A sentence that ends in a colon.
    pub above: String,
    /// Paragraphs, a blank line between two; types are indented.
    pub below: String,
}

/// A change to the source.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fix {
    /// What it does, as a command (`Change to \`name\``).
    pub title: String,
    /// What each place becomes.
    pub edits: Vec<(Span, String)>,
}

impl Diagnostic {
    /// An error in `phase` at `primary`.
    pub fn error(phase: Phase, code: DiagCode, primary: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            kind: DiagKind::Error,
            phase,
            code,
            primary,
            labels: Vec::new(),
            message: message.into(),
            explained: None,
            fixes: Vec::new(),
        }
    }

    /// Says it at length.
    pub fn explain(mut self, above: impl Into<String>, below: impl Into<String>) -> Self {
        self.explained = Some(Box::new(Explained { above: above.into(), below: below.into() }));
        self
    }

    /// Offers each of `names` for what is at `at`.
    pub fn offer(mut self, at: Span, names: &[impl AsRef<str>]) -> Self {
        self.fixes.extend(names.iter().map(|n| Fix {
            title: format!("Change to `{}`", n.as_ref()),
            edits: vec![(at, n.as_ref().to_owned())],
        }));
        self
    }

    /// A resource limit that fired in `phase`.
    pub fn limit(phase: Phase, code: DiagCode, primary: Span, message: impl Into<String>) -> Self {
        Diagnostic { kind: DiagKind::Limit, ..Diagnostic::error(phase, code, primary, message) }
    }

    /// A note in `phase` at `primary`: why the import graph decided a verdict.
    pub fn note(phase: Phase, code: DiagCode, primary: Span, message: impl Into<String>) -> Self {
        Diagnostic { kind: DiagKind::Note, ..Diagnostic::error(phase, code, primary, message) }
    }

    /// An internal compiler error.
    pub fn internal(phase: Phase, primary: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            kind: DiagKind::Internal,
            ..Diagnostic::error(phase, codes::INTERNAL, primary, message)
        }
    }

    /// Adds a secondary label.
    pub fn with_label(mut self, span: Span, message: impl Into<String>) -> Self {
        self.labels.push((span, message.into()));
        self
    }

    /// The total order used to make outputs deterministic: (span, phase, code, message).
    /// The driver prepends the module.
    pub fn sort_key(&self) -> (Span, Phase, DiagCode, &str) {
        (self.primary, self.phase, self.code, self.message.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spec_appendix_lists_every_code() {
        // `docs/spec/appendix-diagnostics.md` has one row per code, `| 1001 | `PARSE_ERROR` |`.
        let appendix = include_str!("../../../docs/spec/appendix-diagnostics.md");
        let source = include_str!("diag.rs");
        let codes = source.lines().filter_map(|l| {
            let l = l.trim().strip_prefix("pub const ")?;
            let (name, rest) = l.split_once(": DiagCode = DiagCode(")?;
            Some((name, rest.split_once(')')?.0))
        });
        // Each row under its phase's section: the code's first digit names the phase.
        let mut section = "";
        let mut rows = std::collections::HashMap::new();
        for l in appendix.lines() {
            if let Some(h) = l.strip_prefix("## ") {
                section = h;
            } else if let Some(r) = l.strip_prefix("| ").and_then(|r| r.split_once(" |")) {
                rows.insert(r.0, section);
            }
        }
        let mut n = 0;
        for (name, code) in codes {
            n += 1;
            assert!(appendix.contains(&format!("| {code} | `{name}` |")), "{code} {name}");
            let phase = match &code[..1] {
                "1" => "Syntax",
                "2" => "Imports",
                "3" => "Names",
                "4" => "Types",
                "5" => "Patterns",
                "6" => "Main",
                "8" => "Backend",
                _ => "Limits",
            };
            assert!(rows[code].starts_with(phase), "{code} {name} is under {}", rows[code]);
        }
        assert_eq!(
            n,
            appendix.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Code")).count()
        );
    }

    #[test]
    fn phase_order_is_elm_evaluation_order() {
        // Patterns (nitpick) runs before the `main` checks (optimize) in Compile.hs.
        assert!(Phase::Types < Phase::Patterns);
        assert!(Phase::Patterns < Phase::Main);
        assert!(Phase::Syntax < Phase::Imports && Phase::Imports < Phase::Names);
    }

    #[test]
    fn the_backend_follows_every_elm_phase_and_is_none_of_them() {
        assert!(Phase::ALL.iter().all(|&p| p < Phase::Backend));
        assert!(!Phase::ALL.contains(&Phase::Backend));
        assert_eq!(Phase::parse("backend"), None);
    }

    #[test]
    fn phase_names_round_trip() {
        for p in Phase::ALL {
            assert_eq!(Phase::parse(p.as_str()), Some(p));
        }
        assert_eq!(Phase::parse("nope"), None);
    }
}
