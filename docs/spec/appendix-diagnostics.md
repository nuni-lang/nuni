# Appendix: diagnostics

Every diagnostic nuni reports has a code (`[PHASE CODE]` in `nuni check`'s output), a phase and a
kind. The phase is the one whose rules it breaks; a module's verdict is its earliest phase with an
error (chapter 00). This list is informative: the rules are the chapters'.

The kind is one of `error` (the program breaks a rule), `limit` (a resource limit fired), `internal
error` (a nuni bug) and `note`. A note explains a verdict the import graph decided (an import cycle,
2005; a blocked module, 2006) and decides nothing: no verdict, first error or exit code counts it. A
module a dependency's module shadows has none: it is never read.

## Syntax

| Code | Name | Meaning |
|---|---|---|
| 1001 | `PARSE_ERROR` | A token sequence that does not parse. |
| 1002 | `TAB` | A tab outside comments and literals. |
| 1003 | `ANNOTATION_NAME_MISMATCH` | An annotation not followed by a definition of its name. |
| 1004 | `UNTERMINATED_COMMENT` | A `{-` with no closing `-}`. |
| 1005 | `UNTERMINATED_LITERAL` | A string or char with no closing quote. |
| 1006 | `INVALID_CHARACTER` | Bytes that are no token. |
| 1008 | `MODULE_NAME_MISMATCH` | A header whose name is not the file's path. |
| 1009 | `DECLARATION_INDENTED` | A declaration that does not start at column 1. |
| 1010 | `MODULE_NAME_MISSING` | A source-directory module with no header. |
| 1011 | `BAD_NAME` | `_x`, `.if`, or a dot after an upper name with no name after it. |
| 1012 | `BAD_NUMBER` | A malformed number. |
| 1013 | `BAD_ESCAPE` | An unknown or malformed escape. |
| 1014 | `BAD_CHAR` | A char literal of other than one character. |
| 1019 | `NOT_UTF8` | A source file that is not UTF-8. |

## Imports

| Code | Name | Meaning |
|---|---|---|
| 2001 | `IMPORT_NOT_FOUND` | An import of a module nothing provides. |
| 2002 | `IMPORT_AMBIGUOUS` | A name that is a local module and a dependency's. |
| 2003 | `IMPORT_AMBIGUOUS_LOCAL` | A module several source directories define. |
| 2004 | `IMPORT_AMBIGUOUS_FOREIGN` | A module several direct dependencies expose. |
| 2005 | `IMPORT_CYCLE` | A note on each cycle member, at its first import into the cycle (imports.cycle). |
| 2006 | `BLOCKED_BY` | A note on a blocked module, one per imported module that has problems (imports.blocked). |

## Names

| Code | Name | Meaning |
|---|---|---|
| 3001 | `UNBOUND_VARIABLE` | A variable that is not bound. |
| 3002 | `SHADOWING` | A binder that shadows a name in scope. |
| 3003 | `DUPLICATE_PARAMETER` | A name bound twice in one pattern list. |
| 3004 | `CYCLIC_VALUE` | Definitions that would evaluate forever. |
| 3005 | `NAME_CLASH` | Two top-level definitions of one name. |
| 3006 | `EXPORT_NOT_FOUND` | An exposed name the module does not define. |
| 3007 | `EXPORT_DUPLICATE` | A name exposed twice. |
| 3008 | `UNKNOWN_TYPE` | A type name that is not defined. |
| 3010 | `IMPORT_EXPOSING_NOT_FOUND` | An import exposing what its module does not expose. |
| 3011 | `IMPORT_CTOR_BY_NAME` | An import exposing a constructor as a type. |
| 3012 | `IMPORT_OPEN_ALIAS` | `import M exposing (Alias(..))`. |
| 3013 | `AMBIGUOUS_NAME` | A name meaning several imported items. |
| 3014 | `DUPLICATE_TYPE` | Two types of one name. |
| 3015 | `DUPLICATE_CTOR` | Two constructors of one name. |
| 3016 | `TYPE_ARITY` | A type applied to the wrong number of arguments. |
| 3017 | `UNBOUND_TYPE_VARIABLE` | A union using an undeclared type variable. |
| 3018 | `ALIAS_TYPE_VARIABLES` | An alias whose variables differ from its parameters. |
| 3019 | `DUPLICATE_TYPE_PARAM` | A type parameter declared twice. |
| 3020 | `RECURSIVE_ALIAS` | Aliases that refer to themselves. |
| 3021 | `DUPLICATE_FIELD` | A record with a field twice. |
| 3022 | `TUPLE_TOO_LARGE` | A tuple of more than three parts. |
| 3025 | `EXPORT_OPEN_ALIAS` | `exposing (Alias(..))` in a header. |
| 3026 | `UNKNOWN_CTOR` | A constructor that is not defined. |
| 3027 | `UNKNOWN_OPERATOR` | An operator not in scope. |
| 3028 | `PATTERN_ARITY` | A constructor pattern of the wrong arity. |
| 3029 | `PATTERN_RECORD_CTOR` | A record alias's constructor as a pattern. |
| 3030 | `ANNOTATION_TOO_SHORT` | An annotation with fewer arrows than parameters. |
| 3031 | `INFIX_CONFLICT` | Operators of one precedence that cannot be grouped. |
| 3032 | `DEBUG_IN_PACKAGE` | `Debug` in a package from a repository. |
| 3034 | `IMPORT_CLOSED_CLASS` | Import exposing `Class(..)` for a class whose methods its module keeps to itself. |
| 3037 | `UNKNOWN_CLASS` | A class name that is not defined. |
| 3038 | `CONTEXT_VARIABLE` | A constraint on a type that is not a variable its context may constrain. |
| 3039 | `CLASS_VARIABLE` | A method whose type does not mention its class's variable, or whose context constrains it. |
| 3040 | `METHOD_BY_NAME` | A method named alone in an `exposing` list. |
| 3041 | `NOT_A_METHOD` | An instance defining a name that is not a method of its class. |
| 3042 | `MISSING_METHOD` | An instance without a method that has no default. |
| 3043 | `DUPLICATE_METHOD` | An instance defining a method twice. |
| 3044 | `INSTANCE_HEAD` | An instance head other than a type constructor applied to distinct type variables. |
| 3045 | `ORPHAN_INSTANCE` | An instance in neither its class's module nor its type's. |
| 3046 | `DUPLICATE_INSTANCE` | A second instance of one class for one type constructor. |
| 3047 | `SUPERCLASS_CYCLE` | A class that is its own superclass, directly or not. |
| 3048 | `UNUSED_IMPORT` | An import, or a name of its `exposing` list, that nothing in the module uses. A warning, and no error. |
| 3049 | `NAMES_DIFFER` | Patterns with `\|` between them that do not bind the same names. |

## Types

| Code | Name | Meaning |
|---|---|---|
| 4001 | `TYPE_MISMATCH` | Two types that do not unify; the message names both. |
| 4002 | `INFINITE_TYPE` | A type that would contain itself. |
| 4003 | `ESCAPED_TYPE_VARIABLE` | A `let` annotation more general than its definition. |
| 4004 | `BAD_EXTENSION` | A record extension filled with a non-record. |
| 4007 | `NO_INSTANCE` | A class predicate on a type no instance covers: a type constructor without one, a function, a record, a tuple or `()`. |
| 4008 | `MISSING_CONTEXT` | A class predicate on an annotation's variable that its context does not entail. |
| 4009 | `AMBIGUOUS_TYPE` | A class predicate on a type variable nothing fixes. |
| 4010 | `SUPERCLASS_INSTANCE` | An instance without an instance of a superclass at its head, or whose context does not entail that instance's. |
| 4011 | `KIND_MISMATCH` | A type of one kind where another is needed: a type applied to arguments it does not take or missing some, a class on a variable or an instance head of another kind. |
| 4012 | `BAD_DERIVING` | A deriving clause naming a class that cannot be derived, or whose instance would need a predicate on something other than one of the type's parameters. |
| 4013 | `OPEN_LET` | A `let` definition without parameters whose annotation leaves its type open, though it does some work or needs a class (types.let.once). |

## Patterns

| Code | Name | Meaning |
|---|---|---|
| 5001 | `REDUNDANT_PATTERN` | A `case` branch no value reaches (patterns.case). |
| 5002 | `MISSING_PATTERNS` | A `case` without a branch for some value (patterns.case). |
| 5003 | `UNSAFE_PATTERN` | A parameter or destructuring that does not match every value (patterns.argument, patterns.destructure). |

## Main

| Code | Name | Meaning |
|---|---|---|
| 6001 | `BAD_MAIN_TYPE` | A `main` that is neither a `Task String ()` nor a `String` (main.type). |
| 6003 | `BAD_MAIN` | A `main` that is a `String` and depends on itself (main.recursive). |

## Backend (reported for what `main` reaches)

| Code | Name | Meaning |
|---|---|---|
| 8001 | `UNSUPPORTED` | A construct the backend does not support yet (records, `Float`, a value defined through itself), or an erroneous expression of a trusted dependency, reached from `main`. |
| 8002 | `UNRESOLVED` | A kernel function reached from `main` at a type the backend has no case for yet (`+` on `Float`, `String.fromFloat`). |
| 8003 | `ENTRY` | The entry rule: the module `nuni build` or `nuni run` is given has no `main`, or its `main` is not a `String` (the text the program prints). |
| 8005 | `GROWING_TYPE` | A use that needs a copy at a type that grows each time round a cycle of uses: one copy for every size of the type. |

## Limits and internal errors (kind `limit` or `internal`)

| Code | Name | Meaning |
|---|---|---|
| 9001 | `NESTING_LIMIT` | Syntactic nesting past the limit. |
| 9002 | `TYPE_DEPTH_LIMIT` | A type deeper than 10,000 levels: one inference builds (Types), a declared type the interface's builder builds (Types, when inference reported none), or an annotation's type canonicalization builds to check it, aliases counted (Names). |
| 9003 | `WORK_LIMIT` | Inference or pattern checking past its work budget (I5). |
| 9004 | `FILE_TOO_LARGE` | A source file of 4 GiB or more. |
| 9005 | `INSTANCE_LIMIT` | Monomorphization past its work budget: 32 nodes made per node of the lowered program, plus 2^20 (one copy of each definition per type it is used at; polymorphic recursion needs infinitely many). |
| 9006 | `HEADER_LIMIT` | A heap object past its 64-bit header's widths: a union with constructors that take fields and more than 256 constructors (an 8-bit tag), or a constructor or closure holding more than 255 pointer-like values (an 8-bit count). |
| 9900 | `INTERNAL` | A nuni bug. |
