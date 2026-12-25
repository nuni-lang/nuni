# Appendix: diagnostics

Every diagnostic elmx reports has a code (`[PHASE CODE]` in `elmx check`'s output), a phase
and a kind. The phase is the one whose rules it breaks; a module's verdict is its earliest
phase with an error (chapter 00). The Elm title is the heading elm 0.19.1 prints for the same
problem (`compiler/src/Reporting/Error/`), the one `elmx_parity` maps to a phase when it
compares verdicts; elmx's message is its own, and positions are compared as a metric only.
This list is informative: the rules are the chapters'.

The kind is one of `error` (the program breaks a rule), `limit` (a resource limit fired; no
verdict of Elm's), `internal error` (a elmx bug) and `note`. A note explains a verdict the
import graph decided (an import cycle, 2005; a blocked module, 2006) and decides nothing: no
verdict, first error or exit code counts it. A module a dependency's module shadows has none
(Elm never reads it).

## Syntax

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 1001 | `PARSE_ERROR` | many, one per parser problem (`UNFINISHED DEFINITION`, `UNEXPECTED CAPITAL LETTER`, …) | A token sequence that does not parse. |
| 1002 | `TAB` | NO TABS | A tab outside comments and literals. |
| 1003 | `ANNOTATION_NAME_MISMATCH` | NAME MISMATCH | An annotation not followed by a definition of its name. |
| 1004 | `UNTERMINATED_COMMENT` | ENDLESS COMMENT | A `{-` with no closing `-}`. |
| 1005 | `UNTERMINATED_LITERAL` | ENDLESS STRING, MISSING SINGLE QUOTE | A string or char with no closing quote. |
| 1006 | `INVALID_CHARACTER` | UNEXPECTED SYMBOL and similar | Bytes that are no token. |
| 1007 | `UNSUPPORTED_SYNTAX` | none | A construct elmx does not implement (GLSL). |
| 1008 | `MODULE_NAME_MISMATCH` | MODULE NAME MISMATCH | A header whose name is not the file's path. |
| 1009 | `DECLARATION_INDENTED` | many (`UNEXPECTED SPACES`, …) | A declaration that does not start at column 1. |
| 1010 | `MODULE_NAME_MISSING` | MODULE NAME MISSING | A source-directory module with no header. |
| 1011 | `BAD_NAME` | many | `_x`, `.if`, or a dot after an upper name with no name after it. |
| 1012 | `BAD_NUMBER` | many (`WEIRD NUMBER`, …) | A malformed number. |
| 1013 | `BAD_ESCAPE` | UNKNOWN ESCAPE, BAD UNICODE ESCAPE | An unknown or malformed escape. |
| 1014 | `BAD_CHAR` | NEEDS DOUBLE QUOTES, MISSING SINGLE QUOTE | A char literal of other than one character. |
| 1015 | `UNEXPECTED_PORT` | UNEXPECTED PORTS | A port outside a `port module`. |
| 1016 | `NO_PORTS` | NO PORTS | A `port module` without ports. |
| 1017 | `PORTS_IN_PACKAGE` | PACKAGES CANNOT HAVE PORTS | A port or `port module` in a package. |
| 1018 | `EFFECT_OUTSIDE_KERNEL` | INVALID EFFECT MODULE | An `effect module` outside elm and elm-explorations. |
| 1019 | `NOT_UTF8` | BAD ENCODING (a build problem) | A source file that is not UTF-8. |

## Imports

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 2001 | `IMPORT_NOT_FOUND` | MODULE NOT FOUND | An import of a module nothing provides. |
| 2002 | `IMPORT_AMBIGUOUS` | AMBIGUOUS IMPORT | A name that is a local module and a dependency's. |
| 2003 | `IMPORT_AMBIGUOUS_LOCAL` | AMBIGUOUS IMPORT | A module several source directories define. |
| 2004 | `IMPORT_AMBIGUOUS_FOREIGN` | AMBIGUOUS IMPORT | A module several direct dependencies expose. |
| 2005 | `IMPORT_CYCLE` | IMPORT CYCLE (one per build) | A note on each cycle member, at its first import into the cycle (imports.cycle). |
| 2006 | `BLOCKED_BY` | none (Elm reports nothing) | A note on a blocked module, one per imported module that has problems (imports.blocked). |

## Names

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 3001 | `UNBOUND_VARIABLE` | NAMING ERROR | A variable that is not bound. |
| 3002 | `SHADOWING` | SHADOWING | A binder that shadows a name in scope. |
| 3003 | `DUPLICATE_PARAMETER` | NAME CLASH | A name bound twice in one pattern list. |
| 3004 | `CYCLIC_VALUE` | CYCLIC DEFINITION, CYCLIC VALUE | Definitions that would evaluate forever. |
| 3005 | `NAME_CLASH` | NAME CLASH | Two top-level definitions of one name. |
| 3006 | `EXPORT_NOT_FOUND` | UNKNOWN EXPORT | An exposed name the module does not define. |
| 3007 | `EXPORT_DUPLICATE` | REDUNDANT EXPORT | A name exposed twice. |
| 3008 | `UNKNOWN_TYPE` | NAMING ERROR | A type name that is not defined. |
| 3010 | `IMPORT_EXPOSING_NOT_FOUND` | BAD IMPORT | An import exposing what its module does not expose. |
| 3011 | `IMPORT_CTOR_BY_NAME` | BAD IMPORT | An import exposing a constructor as a type. |
| 3012 | `IMPORT_OPEN_ALIAS` | BAD IMPORT | `import M exposing (Alias(..))`. |
| 3013 | `AMBIGUOUS_NAME` | AMBIGUOUS NAME | A name meaning several imported items. |
| 3014 | `DUPLICATE_TYPE` | NAME CLASH | Two types of one name. |
| 3015 | `DUPLICATE_CTOR` | NAME CLASH | Two constructors of one name. |
| 3016 | `TYPE_ARITY` | TOO FEW ARGS, TOO MANY ARGS | A type applied to the wrong number of arguments. |
| 3017 | `UNBOUND_TYPE_VARIABLE` | UNBOUND TYPE VARIABLE(S) | A union using an undeclared type variable. |
| 3018 | `ALIAS_TYPE_VARIABLES` | UNUSED TYPE VARIABLE(S), TYPE VARIABLE PROBLEMS | An alias whose variables differ from its parameters. |
| 3019 | `DUPLICATE_TYPE_PARAM` | NAME CLASH | A type parameter declared twice. |
| 3020 | `RECURSIVE_ALIAS` | ALIAS PROBLEM | Aliases that refer to themselves. |
| 3021 | `DUPLICATE_FIELD` | NAME CLASH | A record with a field twice. |
| 3022 | `TUPLE_TOO_LARGE` | BAD TUPLE | A tuple of more than three parts. |
| 3023 | `BAD_PORT` | BAD PORT, PORT ERROR | A port whose type is not allowed. |
| 3024 | `EFFECT_PROBLEM` | EFFECT PROBLEM | An effect manager missing a type or a function. |
| 3025 | `EXPORT_OPEN_ALIAS` | BAD EXPORT | `exposing (Alias(..))` in a header. |
| 3026 | `UNKNOWN_CTOR` | NAMING ERROR | A constructor that is not defined. |
| 3027 | `UNKNOWN_OPERATOR` | UNKNOWN OPERATOR | An operator not in scope. |
| 3028 | `PATTERN_ARITY` | TOO FEW ARGS, TOO MANY ARGS | A constructor pattern of the wrong arity. |
| 3029 | `PATTERN_RECORD_CTOR` | BAD PATTERN | A record alias's constructor as a pattern. |
| 3030 | `ANNOTATION_TOO_SHORT` | BAD TYPE ANNOTATION | An annotation with fewer arrows than parameters. |
| 3031 | `INFIX_CONFLICT` | INFIX PROBLEM | Operators of one precedence that cannot be grouped. |
| 3032 | `DEBUG_IN_PACKAGE` | | `Debug` in a package from a repository. |
| 3034 | `IMPORT_CLOSED_CLASS` | none | Import exposing `Class(..)` for a class whose methods its module keeps to itself. |
| 3037 | `UNKNOWN_CLASS` | none | A class name that is not defined. |
| 3038 | `CONTEXT_VARIABLE` | none | A constraint on a type that is not a variable its context may constrain. |
| 3039 | `CLASS_VARIABLE` | none | A method whose type does not mention its class's variable, or whose context constrains it. |
| 3040 | `METHOD_BY_NAME` | none | A method named alone in an `exposing` list. |
| 3041 | `NOT_A_METHOD` | none | An instance defining a name that is not a method of its class. |
| 3042 | `MISSING_METHOD` | none | An instance without a method that has no default. |
| 3043 | `DUPLICATE_METHOD` | none | An instance defining a method twice. |
| 3044 | `INSTANCE_HEAD` | none | An instance head other than a type constructor applied to distinct type variables. |
| 3045 | `ORPHAN_INSTANCE` | none | An instance in neither its class's module nor its type's. |
| 3046 | `DUPLICATE_INSTANCE` | none | A second instance of one class for one type constructor. |
| 3047 | `SUPERCLASS_CYCLE` | none | A class that is its own superclass, directly or not. |

## Types

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 4001 | `TYPE_MISMATCH` | TYPE MISMATCH | Two types that do not unify; the message names both. |
| 4002 | `INFINITE_TYPE` | INFINITE TYPE | A type that would contain itself. |
| 4003 | `ESCAPED_TYPE_VARIABLE` | none (Elm crashes) | A `let` annotation more general than its definition. |
| 4004 | `BAD_EXTENSION` | none (Elm crashes) | A record extension filled with a non-record. |
| 4005 | `EFFECT_MAP_NOT_POLYMORPHIC` | none (Elm crashes) | A `cmdMap` or `subMap` not general in `a` and `b`. |
| 4007 | `NO_INSTANCE` | none | A class predicate on a type no instance covers: a type constructor without one, a function, a record, a tuple or `()`. |
| 4008 | `MISSING_CONTEXT` | none | A class predicate on an annotation's variable that its context does not entail. |
| 4009 | `AMBIGUOUS_TYPE` | none | A class predicate on a type variable nothing fixes. |
| 4010 | `SUPERCLASS_INSTANCE` | none | An instance without an instance of a superclass at its head, or whose context does not entail that instance's. |
| 4011 | `KIND_MISMATCH` | none | A type of one kind where another is needed: a type applied to arguments it does not take or missing some, a class on a variable or an instance head of another kind. |
| 4012 | `BAD_DERIVING` | none | A deriving clause naming a class that cannot be derived, or whose instance would need a predicate on something other than one of the type's parameters. |

## Patterns

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 5001 | `REDUNDANT_PATTERN` | REDUNDANT PATTERN | A `case` branch no value reaches (patterns.case). |
| 5002 | `MISSING_PATTERNS` | MISSING PATTERNS | A `case` without a branch for some value (patterns.case). |
| 5003 | `UNSAFE_PATTERN` | UNSAFE PATTERN | A parameter or destructuring that does not match every value (patterns.argument, patterns.destructure). |

## Main

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 6001 | `BAD_MAIN_TYPE` | BAD MAIN TYPE | A `main` that is not an `Html msg` or a `Program` (main.type). |
| 6002 | `BAD_FLAGS` | BAD FLAGS | Flags JSON cannot carry (main.flags). |
| 6003 | `BAD_MAIN` | BAD MAIN | A `main` in a recursive group (main.recursive). |

## Backend (not an Elm phase: reported for what `main` reaches)

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 8001 | `UNSUPPORTED` | none | A construct the backend does not support yet (records, `Float`, ports, a value defined through itself), or an erroneous expression of a trusted dependency, reached from `main`. |
| 8002 | `UNRESOLVED` | none | A kernel function reached from `main` at a type the backend has no case for yet (`+` on `Float`, `String.fromFloat`). |
| 8003 | `ENTRY` | none | The entry rule: the module `elmx build` or `elmx run` is given has no `main`, or its `main` is not a `String` (the text the program prints). |
| 8005 | `GROWING_TYPE` | none | A use that needs a copy at a type that grows each time round a cycle of uses: one copy for every size of the type. |

## Limits and internal errors (kind `limit` or `internal`; no verdict of Elm's)

| Code | Name | Elm title | Meaning |
|---|---|---|---|
| 9001 | `NESTING_LIMIT` | none | Syntactic nesting past the limit. |
| 9002 | `TYPE_DEPTH_LIMIT` | none | A type deeper than 10,000 levels: one inference builds (Types), a declared type the interface's builder builds (Types, when inference reported none), or a port's or an annotation's type canonicalization builds to check it, aliases counted (Names). |
| 9003 | `WORK_LIMIT` | none | Inference or pattern checking past its work budget (I5). |
| 9004 | `FILE_TOO_LARGE` | none | A source file of 4 GiB or more. |
| 9005 | `INSTANCE_LIMIT` | none | Monomorphization past its work budget: 32 nodes made per node of the lowered program, plus 2^20 (one copy of each definition per type it is used at; polymorphic recursion, which Elm accepts, needs infinitely many). |
| 9006 | `HEADER_LIMIT` | none | A heap object past its 64-bit header's widths: a union with constructors that take fields and more than 256 constructors (an 8-bit tag), or a constructor or closure holding more than 255 pointer-like values (an 8-bit count). |
| 9900 | `INTERNAL` | none | A elmx bug. |
