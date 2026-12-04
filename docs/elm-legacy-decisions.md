# Elm legacy decisions to revisit

nuni copies elm 0.19.1 exactly first, so the corpus can serve as ground truth. Once the whole
frontend is built and at parity, revisit these decisions. Each change becomes one entry in the
deviations ledger (`parity/ledger.toml`, spec chapter 0) with its own conformance tests.

Started at milestone 2 (2026-11-23) from what building the syntax layer exposed. Keep it
current: whenever parity work uncovers an Elm behaviour that looks like an implementation
accident rather than a language decision, add it here, with where it shows and the spec rule
or review-log entry that documents it. Many of these look like accidents of how Elm's parser
is written rather than language design.

## Language

- **Comparable custom types.** `number`, `comparable`, `appendable` and `compappend` are
  built-in special classes, so a custom type can never be a `Dict`/`Set` key or be sorted with
  `compare`. This is the most common real-world complaint about Elm. First candidate: a small,
  explicit way to declare comparability (or a minimal trait mechanism).
- **Negation by whitespace.** `f -x` passes `-x`, `f - x` and `f-x` subtract, and `-` must
  touch its operand at the start of an expression (`grammar.expr.negation`). A bare `\r`
  changes the outcome. Make `-x` one rule everywhere.
- **Layout special cases.** `let` measures from the keyword's own column (`withBacksetIndent
  3`), `case` branches align on the first, and an aligned token that starts no pattern silently
  ends the block (spec chapter 2). State one offside rule over tokens.
- **16-bit columns.** Elm's columns are `Word16`, so a token 65,536 columns along counts as
  column 1 and can start a new declaration (`layout.column.wrap`). Use plain columns.
- **`\r` column accounting.** A carriage return adds a column in comments and single-line
  strings but not in whitespace (`lex.whitespace.cr-column`). Treat `\r` uniformly (or as a
  line break).
- **`..` is not reserved.** `Symbol.operator` reserves only `.`, `|`, `->`, `=` and `:`, so
  `(..)` is a valid operator reference and exposed operator, rejected only later as unknown.
  Reserve it.
- **Privileges by package name.** Effect modules and infix declarations are allowed only in
  packages whose author is `elm` or `elm-explorations`; packages may not have ports. Grant
  such capabilities through explicit project configuration instead of the author's name.
- **No nested record update.** There is no `{ model | user.name = … }`.
- **GLSL in the core grammar.** `[glsl| … |]` is part of the expression grammar. Drop it (the
  brief already plans this).
- **Unicode 7.0.0 identifiers.** Identifier classes are frozen at the UCD version GHC shipped
  in 2014 (`nuni_syntax::unicode_tables`). Move to a current Unicode version and the
  `XID_Start`/`XID_Continue` definitions.

- **Operators that start with `.` cannot be used infix.** Between operands Elm commits to an
  accessor at the `.` (`Parse/Expression.hs` `accessor`), so `a .| b` is a syntax error although
  `.|` lexes as an operator, and such an operator can only be applied as `(.|) a b`. Found by a
  M3 mutant (spec `grammar.expr.operator`). Either reserve the names or parse them.

- **An explicitly imported type replaces, an opened one merges.** `import A exposing (T)` then
  `import B exposing (T)` silently makes `T` mean `B.T` (`Foreign.hs` `Map.insert`), while
  `exposing (..)` on both makes it ambiguous (`Map.unionWith`). Values merge either way. Make
  both ambiguous at the use (spec `names.import.ambiguous`).
- **`T(..)` of a closed union brings nothing, silently.** Importing `Dict(..)` from a module that
  exposes `Dict` without constructors is accepted and imports no constructors (`toPublicUnion`).
  Report it (spec `names.import.exposing`).

- **A bare-variable alias does not match a rigid.** With `type alias Id a = a`,
  `g : a -> Id a; g x = x` is a TYPE MISMATCH in elm 0.19.1 (`Type/Unify.hs` `unifyRigid`
  rejects any alias). nuni accepts it: a parity gap, confirmed by probe 2026-12-03.
- **Applications of one alias compare arguments only.** With `type alias E r = { r | x : Int }`,
  `f : E { x : String } -> E { x : Bool }; f r = r` is rejected by elm 0.19.1 though both
  expand to `{ x : Int }` (`unifyAlias` never compares expansions). nuni accepts it: a parity
  gap, confirmed by probe 2026-12-03.
- **UTF-8 is not checked on read.** elm 0.19.1 compiles a file with a stray Latin-1 byte in a
  comment (`-- \xE9ab`). nuni rejects it, and spec chapter 1 wrongly says Elm refuses to read
  such files: a parity gap, confirmed by probe 2026-12-03. 0.19.4 does reject them.

## Build and tooling behaviour

- **Silent module shadowing.** A local module named like a dependency's module is never parsed:
  as a root it builds with exit 0 even when it is garbage, and an importer gets `AMBIGUOUS
  IMPORT` (review log, M2 CP8). Report it at the module.
- **Silent offline backtracking.** Offline, Elm's solver quietly settles on whatever versions
  are installed (M2-D1's spike). Say so, or refuse.
- **First error only.** Elm stops at a module's first syntax error. nuni already recovers per
  declaration; keep that.
- **Two parsers.** Elm's AST keeps only positions, so elm-format carries its own parser and the
  two sometimes disagree. nuni's lossless CST serves the compiler and the formatter; keep one.

- **A crash on an ambiguous default import.** A project module named like a default import
  (`src/List.elm`) makes every module's implicit `import List` ambiguous, and elm 0.19.1 dies
  reporting it (`Prelude.last: empty list`: the implicit import has no source region). Found in
  M3 CP3 (`tests/conformance/imports/explicit-list`). Report it at the module that shadows.
- **A cycle hides everything else.** Import cycles are checked before any module
  (`Build.hs:574-585`): a cycle member's own import errors, and every other module's errors, go
  unreported until the cycle is fixed (spec `imports.cycle`). Report both.
- **Kernel imports differ between the root and its dependencies.** A dependency may import
  another kernel package's JavaScript (`SKernelForeign`, `Elm/Details.hs:633`), while the same
  package built as the root must have the `.js` itself (`Build.hs:302-305`). One rule for both.

- **A crash on a record extension bound to a non-record.** `type alias E r = { r | x : Int }`
  applied as `E Int` type-checks, then elm 0.19.1 dies turning the solved type back into an
  annotation (`Used toAnnotation on a type that is not well-formed`, `Type/Type.hs:413`, then
  `thread blocked indefinitely in an MVar operation`). Found planning M4 (one oracle build).
  Report a Types error at the alias application. Upstream: elm/compiler#1785, #2097 (open).

- **A crash on a `let` annotation more general than its definition.** In
  `f y = let g : a -> a; g x = y in g`, the annotation's `a` must stand for `y`'s type, which is
  fixed outside `g`. elm 0.19.1 solves it, then finds the rigid variable no longer generic and
  stops with "You ran into a compiler bug" (`Type/Solve.hs` `isGeneric`). Found in M4 CP3
  (from the source). nuni reports a Types error (`ESCAPED_TYPE_VARIABLE`) at the definition. Upstream:
  elm/compiler#2301, #1839, #1639 (open).

- **An ill-typed unannotated recursive group accepted.** Elm 0.19.1 compiles
  `f child past = case g child of NoneFound -> child :: past; Made newChild -> newChild :: past`
  with `g (Nested d) = Made (f (Nested d) [])` (no annotations), typing
  `f : Nested -> List a -> List a` although `child :: past` forces `past : List Nested`: its
  solver loses a constraint between the group's definitions (the same group with `g`
  annotated is rejected). Found in M4 CP5 (`mdgriffith/elm-markup` `Mark.Edit`, a published
  package). nuni rejects it; a dependency's Types errors do not reject it (Elm built it), and
  the corpus test `dependency_types` keeps such modules to this known list. Upstream (by
  symptom): elm/compiler#2274 (open).

- **Two orders for a field written twice through an extensible alias.** For
  `type alias E r = { r | x : U }` used as `E { x : V }`, solving merges the rows with the
  written field winning (`Type/Unify.hs` `gatherFields`, so the value must be a `U`), but the
  interface type keeps the argument's (`Type/Type.hs:406-407` `variableToCanType`: `{ x : V }`).
  Verdicts agree; the `.elmi` type differs from nuni's (the solved one). Found in the M4 CP4
  review; to be ledgered in CP6. One rule: the written field, in both.

- **A crash on an effect manager's map that is not polymorphic.** With
  `cmdMap : (Int -> Int) -> MyCmd Int -> MyCmd Int`, elm 0.19.1 stops with "You ran into a
  compiler bug … Basics.Int [rank = 1]": `checkMap`'s flexible `a` and `b` must stay generic
  after the check (`Type/Solve.hs` `isGeneric`; they may meet each other). Found in the M4
  CP5 review. nuni reports a Types error (`EFFECT_MAP_NOT_POLYMORPHIC`; driver test
  `an_effect_map_that_is_not_polymorphic_is_a_types_error`).

- **A hang on two rows over one tail.** `f : { a | x : U } -> { a | y : U } -> U` applied as
  `f r r` asks `a` to be `{ a | y }` and `{ a | x }` at once; elm 0.19.1 loops forever (killed
  after 60 s, M4 CP4 review). nuni stops at the type-depth limit (`TYPE_DEPTH_LIMIT`, sema
  test `rows_sharing_a_tail_end_at_the_depth_limit`). An occurs check on rows would make it
  an ordinary infinite-type error. Upstream: elm/compiler#2108, #2106 (open).

- **Crashes on unannotated code.** With every annotation removed, elm 0.19.1 crashes on 85 of
  the 1,894 corpus members: 74 with `Map.!: given key is not an element in the map` (reduced:
  `map f (Tree a ts) = Tree (f a) (forestMap f ts)` and `forestMap f = List.map (map f)`,
  used from another module), 11 with `Data/Vector/Generic/Mutable.hs:703 index out of bounds`
  (reduced from microelm/elm-peg). nuni accepts both (conformance
  `types/unannotated-oracle-crash{,-map}`; ledgered). Upstream: elm/compiler#2207, #2119.

- **Polymorphic recursion only through another definition.** An annotated definition may use
  itself only at its annotation's rigid type (`f : a -> Int` cannot call `f [ x ]`, nor
  `depth : Nested a -> Int` recurse at `Nested (List a)`), yet the same call through another
  member of its group is accepted (`f` calling `h [ x ]` with `h : b -> Int`, `h y = f y`).
  This follows from `Type/Solve.hs`: a definition's rigid variables are introduced (not
  generic) while its own body is solved, and `makeCopy` copies only generic variables. The
  annotation already gives the scheme, so self-use could be polymorphic too. nuni follows
  Elm (conformance `types/annotated-self-recursion.elm`, `types/annotated-nested-recursion.elm`,
  `types/annotated-recursion-through-member.elm`; found by the M4 acceptance test).
  After parity nuni forbids the through-another-definition case as well, and non-regular
  types with it (`language-ideas.md`, Backend: decisions; owner, 2026-12-04).

- **Literal patterns are compared by spelling.** Exhaustiveness compares a `Char` or `String`
  pattern's escaped text, not its value (`Nitpick/PatternMatches.hs` over `ES.String`), so
  `'A'` and `'\u{0041}'` are different patterns (both may appear; neither is redundant) while
  `"it's"` and `"it\'s"` are the same. The encoding of `\u{FFFF}` takes the surrogate-pair
  path with a floor division and gives `\uD7FF\uDFFF` (`Elm/String.hs` `writeChunks`, `code <
  0xFFFF`). nuni copies both (`nuni_canon` `literal`; conformance `patterns/literal-*`).

- **Missing patterns hide what they cannot list.** When a column lacks some constructors, Elm
  reports only those, never a present constructor's missing arguments (`case m of Just True`
  reports `Nothing`, not `Just False`); a literal column reports `_`; a finite list prints its
  entries in reverse and unspaced (`[_,B _]` for `[ B _, _ ]`, `Reporting/Error/Pattern.hs`
  `delist`). nuni prints the same, at most four.

- **Pattern errors in traversal order.** Elm lists a module's pattern errors as
  `Nitpick/PatternMatches.hs` walks it: definitions in dependency order, a `case`'s scrutinee
  before the `case` itself, a record's fields by name. The error it shows first is then often
  not the earliest in the file (`b` used by an earlier `a`, `{ b = …, a = … }`). nuni lists
  every module's diagnostics by position (I12), so the two first errors can differ; a metric
  only (`patterns.case`, spec chapter 7).

## Keep

No runtime exceptions; exhaustive pattern matching; no shadowing; user-defined operators only
in core libraries; Elm's error-message quality.
