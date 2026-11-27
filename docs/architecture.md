# nuni — architecture plan: the frontend

Scope comes from `docs/brief.md`, and everything it states is LOCKED. This plan restates the
brief only where the design depends on it.

## Problem & goals
Build nuni's frontend, a Rust library plus a developer CLI. It turns Elm-syntax source into a lossless, recovering CST, canonicalizes it, infers types, checks exhaustiveness and produces a typed IR. Parity with the official compiler proves it correct, and a normative spec pins the language down.

The brief's LOCKED goals:
- **Gate A:** the same verdict and rejecting phase per module as the reference (elm 0.19.1 plus the ledger).
- **Gate B:** the same normalized type per top-level definition.
- **Metrics:** first-error position, type-error regions, alias-preserving types.
- **Lossless:** for any byte string up to 4 GiB.
- **Recovery locality:** I9.
- **Speed:** at least 10x the fastest release; lex+CST at least 1M lines/s on one thread.
- **Memory:** peak RSS below the fastest release.
- **Robustness:** no panic, stack overflow or hang.
- **Spec:** every rule tested.

This plan adds **Check R** (M3): name resolution and operator structure must match the oracle's `.elmo` output. Gates A and B cannot see a wrongly bound name or a mis-associated operator whose types coincide.

## Non-goals
As in the brief:
- a backend, optimization or JS;
- a formatter, LSP, test runner or incremental checking (for now);
- a package manager or interface cache;
- GLSL, Windows or 0.19.4;
- Elm compatibility after parity.

Parity scaffolding is isolated and marked for removal: kernel imports, effect modules, ports, infix declarations, `main` checks and the Elm project loader.

## Constraints
- **Toolchain.** `rust-toolchain.toml` pins `nightly-2026-11-04` with the components `rustc`,
  `cargo`, `rust-std`, `rust-src`, `miri`, `rustfmt` and `clippy`.
  - That pin is rustc 1.101.0-nightly 708c94ef0 (2026-11-03), the build Polonius was verified on.
    Nightlies are named by publication date, one day after the commit date.
  - Edition 2024.
  - That nightly's borrow checker defaults to Polonius (`-Z help` shows `polonius` with
    default `next`). Code may rely on it.
  - `#![feature(portable_simd)]` was verified: a `u8x64` compare to bitmask works.
- **License.** MIT OR Apache-2.0.
- **Clean room.** Spottt/elm-compiler is not read for code. elm/compiler's Haskell source is
  read as a spec, never translated.
- **Oracle.** The official binaries, frozen by SHA-256, are harness dependencies only.
  - elm 0.19.1 linux-x64 is `f8f12a61a61f64ac71a85d57284cc4d14fb81f1cbebb8b150839d9731034092e`.
  - Spike: it builds offline under `unshare -rn` with an `ELM_HOME` pre-filled from a copy of
    `~/.elm/0.19.1`, which provides `registry.dat` and per-package `artifacts.dat`.
- **Platforms.** Linux and macOS, x86-64 and ARM64. Performance is measured on a Ryzen 9
  5900X: 12 cores, 24 threads, AVX2, no AVX-512.

## Current state
A `cargo new` skeleton and `docs/brief.md`.
- `~/.elm/0.19.1` has elm/core, json, bytes, html, random, time and virtual-dom, but no elm/browser.
- `~/.elm/0.19.3` has only `registry.dat`.
- No `elm` binary is on PATH.

Facts verified in elm/compiler at tag `0.19.1`, which the design relies on:
- **Kernel code.**
  - Kernel variables generate no constraint (`Type/Constrain/Expression.hs:49`).
  - Kernel code is allowed only for `elm` and `elm-explorations` (`Elm/Package.hs:83`).
  - A kernel import needs `src/Elm/Kernel/X.js` to exist (`Build.hs:305`).
  - Infix declarations are parsed only in kernel projects (`Parse/Module.hs:81`).
  - Port and effect-module misuse is a syntax error (`Parse/Module.hs:107-138`).
- **Error classes** are `BadSyntax`, `BadImports`, `BadNames`, `BadTypes`, `BadMains`, `BadPatterns` (`Reporting/Error.hs:53`; this is declaration order). Elm *evaluates* them in the order syntax, imports, canonicalize, typeCheck, nitpick (patterns), optimize (`main`), and each phase short-circuits the next (`Compile.hs:44-45`).
- **Imports.**
  - Imports resolve per package, against direct dependencies only (`Details.hs:333,443`).
  - Not-found and ambiguous imports are `BadImports` on the importer (`Build.hs:278-309`).
  - A cycle fails the whole build (`Build.hs:585`).
- **`main` checks** run in every module that defines `main` (`Optimize/Module.hs:194,246`).
- **Applications.** Modules built as an application belong to `author/project` (`Package.hs:117`).
- **Lexing.**
  - Columns count characters (`Parse/Variable.hs:308`).
  - `\r` in whitespace adds no column, but adds one inside comments (`Parse/Space.hs:146,170,234`).
  - NUL is valid in comments and strings (`Space.hs:161`, `String.hs:205`).

## Components
A Cargo workspace. A crate exists only where its boundary enforces something.

| Crate | Responsibility | Must not |
|---|---|---|
| `nuni_base` | Byte spans, IDs, symbol interner, diagnostics, a fast hasher, index vectors | know any syntax |
| `nuni_syntax` | lexer, lossless CST, recovering parser, printer, typed AST views | resolve names or see other modules. Its only dependency is `nuni_base`, so the future formatter carries no semantics |
| `nuni_ir` | data definitions: HIR, type table, schemes, typed IR, `Interface` | hold algorithms beyond construction and traversal. It is the contract for sema, recheck and the backend |
| `nuni_sema` | default imports, canonicalization, inference, exhaustiveness, interface extraction, `elm_compat` rules | do IO, or see other modules except through `Interface` |
| `nuni_recheck` | independently verifies a typed IR | depend on `nuni_sema` (enforced by the crate graph) |
| `nuni_driver` | import graph, parallel scheduling, results; a pure function from in-memory `Project` to results | touch filesystem, network or `elm.json` |
| `nuni_elm_project` (scaffolding, std-only) | reads `elm.json`, `$ELM_HOME` (default `~/.elm`) and source dirs, and builds a `Project` | be a dependency of any frontend crate |
| `nuni` (bin) | `dump`, `check` | contain semantics |
| `nuni_parity` (bin, `publish = false`) | corpus manifest, fetcher and solver; oracle runner and cache; `.elmi`/`.elmo` decoders; ledger; report; conformance runner; spec coverage; mutants; `bench` | be a dependency of any library crate |
| `fuzz/` | cargo-fuzz targets | — |

The frontend crates and the CLI use `std` only. `nuni_parity` may use crates for HTTP, zip,
JSON, SHA-1 and SHA-256.

## Interfaces
Signatures are shapes only. Private names are left to the milestones.

**`nuni_base`**
- `Span { file: FileId(u32), start: u32, end: u32 }`, as byte offsets.
- `LineIndex`, built per file from newline and comment ranges that the lexer supplies, converts a
  span to (line, Elm column) for parity and to UTF-16 for a future LSP. An Elm column counts
  code points, except that `\r` outside comments adds nothing.
- `Diagnostic { kind: Error | Limit | Internal, phase: Phase, code: DiagCode, primary: Span, labels: Vec<(Span, String)>, message: String }`.
  `phase` is the phase that was running when the diagnostic was raised.
  `Phase` is totally ordered: `Syntax < Imports < Names < Types < Patterns < Main`, which is
  the order in which Elm runs its phases (see Current state). `DiagCode` is a stable `u16`, documented in the spec appendix.

**`nuni_syntax`**
- `SourceText::new(Vec<u8>) -> Result<SourceText, TooLarge>` refuses inputs of 4 GiB or more,
  and pads the buffer with 64 zero bytes.
- `lex(&SourceText) -> Tokens`.
- `parse(&SourceText, &Tokens, ParseOptions { kernel: bool, package: bool }) -> SyntaxTree`
  never fails, and the tree carries its syntax diagnostics.
- `SyntaxTree::print(&SourceText) -> Vec<u8>`.
- Typed views (`ast::Module`, `ast::LetExpr`, …) are `Copy` wrappers of a `NodeId`. Their
  accessors return `Option` and iterate children in source order.

**`nuni_sema`**
- `default_imports(package) -> &[ImportSpec]` is empty for elm/core. The driver uses it to
  build the graph and sema uses it to resolve names, so the two agree.
- `analyze(&ModuleInput, &DepInterfaces) -> ModuleOutput`.
  - `ModuleInput` carries the module ID, package, `ParseOptions`, the kernel modules
    available to it, `&SyntaxTree` (which owns its `Tokens`), `&SourceText`, the file's
    `NameSyms` (see Symbols) and, from M4, the session's field rank (field symbols ordered by
    string, computed once after the phase-2 merge).
  - `DepInterfaces` is indexed by `ModuleId`. The importing module's own name-to-`ModuleId`
    map comes from the driver, already resolved per package scope.
- `ModuleOutput { interface: Arc<Interface>, typed: TypedIr, diagnostics }`. An interface is
  always produced, and erroneous parts carry the poison type `Error`.

**`nuni_recheck`**: `recheck(&TypedIr, &DepInterfaces) -> Result<(), Vec<RecheckError>>`.

**`nuni_driver`**: `check(&Project, &Options) -> ProjectResult`.
- **`Project`** is a list of packages plus the root application or package:
  - `Package { name, direct_deps: Vec<PackageIdx>, exposed: Vec<ModuleName>, kernel_modules: Vec<ModuleName>, modules: Vec<ModuleSource { name, bytes, in_source_dir }> }`; `in_source_dir` is true for every module found in a source directory, which must have a header naming it, and false for a standalone file (`nuni dump`), which Elm accepts headerless as `Main`;
  - the root's imports resolve against its own modules and its direct dependencies' exposed
    modules. Each package's imports resolve the same way.
- **`Options`** are `{ threads, retain: Retain::{InterfacesOnly, TypedIr}, through: Phase }`;
  analysis stops after `through` (default `Main`), and verdicts use diagnostics up to it (M3).
- **`ProjectResult`** is, per analyzed module, its package, its resolved imports and
  `ModuleOutcome { verdict, diagnostics, typed: Option<TypedIr> }`, plus a
  `ModuleId → Arc<Interface>` table (each interface names its module) and project errors
  (M3).
  Gate B needs `Retain::TypedIr`.
- **Verdicts.** The first matching rule wins, which mirrors `Build.hs:323-492`:
  1. `Reject(Syntax)`, for the module's own syntax errors, including a header whose name does
     not match the file path.
  2. `ProjectError`, for a member of an import cycle. Cycles are computed only over modules
     that have no syntax errors, and before any module is checked (`Build.hs:574-585`), so a
     cycle member's own import errors do not decide its verdict.
  3. `Reject(Imports)`, for its own import errors.
  4. `Blocked`, when any import is `Reject`, `Blocked`, `ProjectError`, `Limit` or `Internal`,
     and for a module that a direct dependency's exposed module shadows (Elm never reads it).
     Names, types, patterns and `main` are then not compared.
  5. `Internal`, if any diagnostic has kind `Internal`.
  6. `Limit`, if any diagnostic has kind `Limit`.
  7. `Reject(p)`, where `p` is the earliest phase of an `Error` diagnostic, from Names through
     Main.
  8. `Accept`.
- **Milestone projection.** At a milestone that checks phases only up to `p`, the harness
  counts an oracle `reject q` with `q > p` as `accept`. Through Syntax, an oracle `blocked` or
  `project-error` is also `accept` (those modules parsed; `excluded` stays excluded, because Elm
  checks cycles before reporting syntax). nuni `Limit` and `Internal` diagnostics from phases
  after `p` do not decide the verdict, and a nuni `Internal` still fails the run.
- **Import errors:** not found, ambiguous, ambiguous-local and ambiguous-foreign become
  `Imports` diagnostics on the importing module.

## Data formats & layout

### Source and tokens
- **Source.** One buffer per file, padded with 64 zero bytes so SIMD loads need no tail path.
  A zero byte is only a *possible* end: the lexer confirms the end by position. NUL inside
  comments and strings is content.
- **Tokens** (struct-of-arrays):
  - `kind: Vec<TokenKind(u8)>` and `start: Vec<u32>`, with a final sentinel equal to the
    length;
  - token `i` spans `start[i]..start[i+1]` and is non-empty;
  - tokens tile the file, trivia included (whitespace, newlines, comments, doc comments,
    invalid bytes), so the token stream alone is lossless.
- **Parser view** (struct-of-arrays over the significant, non-trivia tokens):
  - `sig: Vec<u32>`, the index of each significant token;
  - `sig_kind: Vec<u8>`;
  - `sig_col: Vec<u32>`, the Elm column as a `u16` (Elm's `Word16`, which wraps; layout compares
    it as `u16`), plus a bit set when the token's Elm position equals the previous significant
    token's end.

  Doc comments are significant tokens: Elm's whitespace stops at `{-|`, so they are syntax.

  The parser's hot loop reads these three arrays in order and never scans text. Layout rules
  compare `sig_col`.
- **Lexer algorithm.**
  - 64-byte blocks are classified into bitmasks with `std::simd` (simdjson-style).
  - A scalar twin lexer always exists and must produce identical output (I4).

### CST
- **Layout.** A flat **postorder** array per file, `NodeId(u32)` index (Carbon):
  `Node { kind: SyntaxKind(u16), flags: u16, first_token: u32, end_token: u32, subtree_size: u32 }`,
  16 bytes.
  - Token ranges are half-open.
  - A node's subtree occupies `[id + 1 - subtree_size, id]`.
  - Children are found by stepping back from `id - 1` by `subtree_size`. Views reverse the
    order to source order.
- **Why postorder.** The parser emits a node when it closes. Wrapping an already-built prefix
  (application `f a b`, `p as x`, `a -> b`, operator chains) therefore needs no fixup or
  insertion, which keeps construction O(n).
- **Recovery and coverage.**
  - Recovery adds `Error` nodes, which wrap skipped tokens, and `Missing` nodes, which have
    `first_token == end_token`.
  - The root covers `[0, n)`.
  - The last child is an `Eof` node that owns trailing trivia.
  - Each node owns its leading trivia.
- **`else if` chains** are one flat `If` node, as in Elm's `Src.If`.
- **Memory.** About 16 bytes × nodes plus 5 bytes × tokens, with no pointers, per-node
  allocation, or reference counts.
- **After lowering**, a module's `Tokens` and `SyntaxTree` are freed in `check` mode; the
  `SourceText` and `LineIndex` are kept for diagnostics. This bounds peak memory.

### Symbols
- **`Symbol(u32)`** comes from one session interner with **deterministic IDs**.
  - In phase 1, each file interns into its own local table, without locks.
  - In serial phase 2, the local tables are merged into the global table in sorted
    (package, module) order. Each file's **`NameSyms`** is one `Vec<(u32, u32)>` of
    (qualifier, name) symbols, indexed by the ordinal of its name-bearing tokens; phase 2
    rewrites it in place from local IDs to global ones. Sema reads it and never re-hashes text.
  - Phase 1 interns every name-bearing token text and every dotted qualifier prefix (such as `Html.Attributes`). Phase 2 interns the package and module names from `Project`.
  - In phase 3 the interner is read-only, and an attempt to intern is a bug caught by a debug assertion. A later serial merge of more local tables, as used by fuzz targets against prebuilt interfaces and later by incremental checking, appends new IDs and never changes existing ones. Names that sema generates itself use module-local IDs, never new `Symbol`s.
- **Resolving a symbol to `&str`** is lock-free.
- **Well-known names** are pre-interned constants.
- **I12.** No user-visible output, persisted format or diagnostic choice depends on the
  numeric order of symbols. Ordering visible to users is by string.

### HIR (`nuni_ir`)
- **Arena layout.** Per module, struct-of-arrays:
  - `exprs: Vec<ExprKind>`, indexed by `ExprId(u32)`, each `ExprKind` at most 16 bytes;
  - variable-length children in `extra: Vec<u32>` as `(start, len)` ranges, Zig-style;
  - `expr_span: Vec<(u32, u32)>`, byte offsets parallel to `exprs` (8 bytes, no `FileId`).
    The CST `NodeId` is recoverable only while the tree is retained (`dump`); the driver
    frees the tree after `analyze` returns;
  - patterns and type annotations laid out the same way.
- **Name references.**
  - `GlobalRef { module: ModuleId, item: ItemRef }`, where `ItemRef(u32)` holds the kind
    (value, ctor, union or alias) in its top 2 bits and an index into the matching `Interface`
    vector below it.
  - The index is the same in the home module and in importers.
  - Locals are `LocalId(u32)`; kernel references are `Kernel(Symbol, Symbol)`.
- **Operator chains.** The parser keeps them flat; canonicalization resolves precedence with
  shunting-yard.
- **Spines.** Resolved binary operators, `else if` chains, type-arrow chains and `::` pattern chains form spines (flat in the CST), and **every HIR pass
  (sema, recheck, exhaustiveness, printers) walks spines iteratively**. Recursion depth is
  bounded by CST nesting, which is limited by I5, not by the chain length. Type terms can grow
  deep without any CST nesting (`x2 = [x1]`, …), so type-term depth also has a limit (I5).
- **Definition order.** Definitions are grouped into SCCs (Tarjan) at the top level and in
  every `let`, in dependency order.

### Types
- **Inference** is direct level-based HM (Rémy; Kiselyov, "How OCaml type checker works")
  over the HIR in SCC order, with no materialized constraint tree.
  - State is per module, in flat arrays indexed by type variable, with no per-variable
    allocation. It is dropped after the module.
  - Annotated definitions are generalized from their annotation before their bodies are
    checked.
  - Variable contents are: flexible or rigid with an optional class (`number`, `comparable`,
    `appendable`, `compappend`); `App`, `Fn`, `Record(fields, ext)`, `Unit` and `Tuple`;
    `Alias(name, args, actual)`; and `Error`.
  - Record unification merges field lists, unifying shared fields in field-name order (a
    per-module field rank; never symbol order, I12). A failed unification reports
    every mismatched field, sorted by name (I12).
- **Output types** are hash-consed into an immutable `TypeTable` (`TypeId(u32)`, equality in
  O(1); modulo aliases through a side array, M4), read through a borrowed view so its storage
  can change inside `nuni_ir` alone.
  - Aliases are kept as `Alias` nodes wrapping their expansion.
  - The table is filled once per union-find root after inference freezes, so it costs time
    linear in the number of distinct types.
- **Interfaces** publish a frozen, self-contained `TypeTable` holding only the types they
  reference, behind `Arc`. Importers instantiate from it, so there is one output
  representation. Instantiation preserves sharing, and is linear in the distinct `TypeId`s it
  reaches (I5).

### Typed IR
The HIR plus:
- `expr_type` and `pat_type` (`Vec<TypeId>`);
- `def_scheme` (quantified variables, as a range of one shared pool, plus a `TypeId`; the
  same `Scheme` shape in interfaces), and per binder `local_type` and `local_quant` (empty
  when monomorphic; destructured locals generalize one by one) (M4);
- `inst`, sorted by `ExprId`, as `(ExprId, start, len)` into `inst_args: Vec<TypeId>`. It
  holds the instantiation of every use of a generalized definition or generalized `let`
  local, in quantifier order;
- a field access's or update's record type is the `expr_type` of its record child (records
  are canonical: flat, `ext` a variable, `Error` or absent, M4).

`Retain::InterfacesOnly` drops the HIR and the typed IR once the interface is published.

### Interface (in memory only; no on-disk cache, LOCKED)
`Interface { module: ModuleId, canonical: "pkg:Mod.Name", values: Vec<IValue { name, scheme, exposed }>, ctors: Vec<ICtor { union, tag, scheme }>, unions: Vec<IUnion { name, params, ctors, visibility: Open|Closed|Private }>, aliases: Vec<IAlias>, binops: Vec<IBinop { name, func, assoc, prec }>, by_name: sorted Vec<(Symbol, ItemRef)>, types: Arc<TypeTable> }`.
- `values` is in the home module's definition order.
- `by_name` is sorted by (Symbol, namespace) and used only by canonicalization. Namespaces
  are value, constructor, type and alias, so `Foo` as a type and `Foo` as a constructor
  coexist. Operators are looked up in `binops`, sorted by name.

### Parity record (persisted; JSON Lines; one file per project per tool)
Each line describes one module:
```
{"project":"<id>","module":"A.B","verdict":"accept|reject|blocked|project-error|limit|internal|excluded",
 "phase":null|"syntax|imports|names|types|patterns|main","reason":null|"<text>",
 "first_error":null|{"start":[line,col],"end":[line,col]},
 "types":{"<def>":"<normalized type>"}, "types_alias":{...}, "resolved":{"<def>":"<resolution digest>"}}
```
- Lines and columns are 1-based Elm columns.
- `types` is filled only for accepted modules.
- The project ID is `<author>/<pkg>@<ver>`, `app:<name>@<sha12>`, or `test:<path>@<sha12>`.
- **Gate A** compares `verdict` and `phase`. A record whose `verdict` is `limit`, `internal`
  or `excluded` on either side is counted and listed, never matched. `internal` on the nuni
  side is a bug.
- **Cycles.** Elm fails the whole build and names one cycle. The harness records `project-error`
  for the modules Elm names and `excluded` (`build-failed`) for every other module. Gate A then
  requires that nuni reports at least one `ProjectError` and that Elm's cycle is a subset of
  nuni's.
- **Check R** compares `resolved` per top-level definition. The oracle side comes from
  `.elmo` `Opt.Expr`, which lowers infix operators to calls (`Optimize/Expression.hs:83`). The
  digest is therefore source-form-independent: `G ; O` (amended at M3: `.elmo` reorders record
  fields, `let` groups and `case` branches, so both parts are order-free), where
  - `G` is the sorted, comma-separated set of globals (`pkg:Mod.name`, `app` for applications)
    the definition's own expression references, without itself, with
    `elm/core:Basics.negate` for unary minus; kernel references are not globals;
  - `O` is the sorted, space-separated multiset of operator trees: one per call whose callee is
    an infix operator's target function or `Basics.negate`, however it was written, that is not
    itself a direct argument of such a call, printed nested as `callee(arg,arg)`; arguments
    that are not such calls print as `_`.
  - The text is `G`, then ` ; `, then `O` (a definition with neither is ` ; `).
  - Rules both sides follow (settled at M3 checkpoint 1 from `.elmo` and `Optimize/*.hs`): a
    definition is a top-level value, including a record alias's constructor; ports, union
    constructors and generated effect-manager functions are not definitions, but references
    to them are globals (`Task.perform` references `elm/core:Task.command`); constructors used
    as values are globals (`VarGlobal`, `VarBox`, `VarEnum`), in patterns they are not;
    `True` and `False` are literals; `Debug` functions are `elm/core:Debug.*` wherever used;
    a self tail call adds no global; cycle members reference each other as globals.

**Normalized type grammar** (W3C EBNF; whitespace between tokens is insignificant, because
the comparator parses both sides):
```
T      ::= F ("->" T)?
F      ::= Con A+ | A
A      ::= Con | Var | "()" | "(" T "," T ("," T)? ")" | "{" (Var "|")? Fields? "}" | "(" T ")"
Fields ::= Name ":" T ("," Name ":" T)*
Con    ::= Pkg ":" ModName "." Upper        (* elm/core:Basics.Int *)
Var    ::= ("number"|"comparable"|"appendable"|"compappend"|"t") Digit+
```
- Aliases are fully expanded in `types` and kept in `types_alias`.
- Variables are renumbered from 0, in left-to-right preorder of first occurrence, with one
  counter for all classes.
- Fields are sorted by name.
- The package of any module checked as an application, Elm's `author/project`, prints as
  `app`.
- The harness owns the single printer, parser and comparator. A property test checks that
  parse after print is the identity.

### Oracle cache (persisted, outside git)
- **Address.** Content-addressed: `$NUNI_CACHE/oracle/<sha12-of-binary>/<sha12-of-input>/`, with `NUNI_CACHE` defaulting to `~/.cache/nuni`. The input hash covers the exact input tree (sources, the generated `elm.json`), the variant (`pristine`, `rewrite-exposing`, `stripped-annotations`, `stripped-rewrite`), and the invocation: arguments, the module list, the verdict method and the runner version. This covers corpus projects, conformance tests, negative cases and mutants alike.
- **Contents.** Raw oracle output: exit status, `--report=json`, and the `.elmi` and `.elmo` bytes. Parity records are derived on read by the current decoder, normalizer and ledger, so a change to any of them never serves stale results.
- **Writes** are atomic (a temporary directory, then rename). Only runs that produced a verdict are cached.

### Corpus manifest (committed: `parity/corpus.toml`)
- The registry snapshot date, with the SHA-256 of `/all-packages`.
- Per package: name, version, the zipball SHA-1 from `endpoint.json`, and the exact dependency versions the harness solver chose (newest first, backtracking, deterministic).
- Per app: repo, commit, and source directories.
- Exclusions, each with a reason: `glsl`, `oracle-crash`, `oracle-timeout`, `unbuildable` or `unfetchable`.
- The registry snapshot itself is committed (`parity/all-packages.json`).
- Sources are fetched to `$NUNI_CACHE/corpus/src/<author>/<pkg>/<ver>/` and never committed. Extraction rejects absolute paths, `..` and symlinks.

### Deviations ledger (committed: `parity/ledger.toml`)
- **Entry fields:** `id`, `kind`, `versions`, `description`, and `test` (a conformance test path).
  - `kind` is one of `normalize` (adjusts oracle output), `adopt-fix` (prefer a later release), `decline-bug` (no release is right) or `exclude`.
- Each rule is implemented in harness code keyed by `id`, and the report counts how often it fires.
- **Seeds:** `elm-0.19.2-zero-based-regions` (normalize), plus fixes from the release notes and Zokka's `FIXED_BUGS.md`.

### Conformance tests (committed: `tests/conformance/**`)
- A test is either a single `.elm` file or a directory whose `Main.elm` carries the header:
  ```
  -- nuni-test: <rule-id>[, <rule-id>]*
  -- expect: accept | reject <phase>
  -- expect-type: <def> : <normalized type>          (zero or more)
  -- expect-resolved: <def> = <resolution digest>     (zero or more)
  -- ledger: <id>                                     (required if the oracle disagrees)
  ```
- The runner checks nuni against the header, and the header against the oracle.

### Spec (committed: `docs/spec/NN-<chapter>.md`)
- **Chapters:** lexical structure, layout, grammar, modules and imports, names and scope, types and inference, patterns and exhaustiveness, evaluation (informative), and an appendix of diagnostics.
- **Rules.** Each opens with a stable dotted ID and an HTML anchor, e.g. `**[lex.comment.nested]**`.
- **Notation.** The grammar uses W3C EBNF, in `ebnf` blocks. Typing rules use KaTeX, in `$$…$$`.
- **Coverage.** `nuni_parity spec-coverage` fails on any rule without a test, and on any test that cites an unknown ID.

## Concurrency model
`check` runs on a fixed pool of `threads` OS threads under `std::thread::scope`.
- **Stack size.** Every thread that parses or analyzes, including the driver's workers and
  the threads that `dump` and the fuzz targets spawn for that purpose, is created with an
  explicit 64 MiB stack. I5 relies on it.
- **Phase 1:** parallel lex and parse, with interning into file-local tables.
- **Phase 2:** serial.
  - Merge symbols.
  - Resolve every import against its package scope, attaching `Imports` diagnostics to the
    importing module.
  - Find cycles: members get `ProjectError`, and their dependents are pre-marked `Blocked`
    (as are, later, dependents of an `Internal` or `Limit` module).
  - Seed each schedulable module's counter of unfinished dependencies.
- **Phase 3:** analyze each module when its imports have published interfaces.
  - A ready queue sits behind one mutex and condvar; module granularity makes contention
    negligible.
  - Each analysis runs under `catch_unwind`. A panic gives `Internal` and a poison interface,
    and the module's dependents are released as usual, so the pool always drains. No build
    profile may set `panic = "abort"`.
  - An interface is published before its dependents are released.
- **Ownership and locks.**
  - Each module's slot owns its sources, tokens and tree.
  - One thread owns each analysis's inference state and arena.
  - Interfaces are immutable once published.
  - Phase 3 takes no lock other than the queue mutex.
- **Determinism.** Outputs are sorted by (module, span, phase, code, message) before they are
  returned (I8, I12).

## Invariants
| # | Invariant | Runtime check | Test |
|---|---|---|---|
| I1 | Tokens tile the file; each is non-empty; the sentinel equals the length. | debug assertion after `lex` | fuzz `lex_roundtrip` |
| I2 | `print(parse(x)) == x` for every byte string. | none | fuzz, whole corpus |
| I3 | CST well formed. Postorder with consistent `subtree_size`. Children's ranges are ordered, disjoint and inside the parent; tokens that lie in no child belong to the parent. The root covers `[0, n)`, with `Eof` last. | `SyntaxTree::verify()` (debug, tests) | fuzz, corpus |
| I4 | The SIMD lexer and the scalar lexer agree. | none | fuzz `lex_simd_vs_scalar` |
| I5 | Bounded resources. CST nesting depth is at most 512, and type-term depth at most 10,000; beyond either, `Limit`. Inference work is bounded by a constant × (module tokens + distinct `TypeId`s reached while instantiating interface types); beyond that, `Limit`. HIR passes walk spines iteratively. A limit must never fire on corpus code. | counters | fuzz, adversarial workloads, corpus count of `limit` = 0 |
| I6 | `Error` unifies silently: unification never fails at an `Error` node, so a poisoned part (an earlier error, or a failed unification, which Elm also turns into `Error`) adds no diagnostic of its own. A later mismatch between the real parts around it is still reported, as Elm does (`[ [ 1, "a" ], "b" ]` gives two). | a test per form that a poisoned child adds no Types diagnostic | corpus and mutants (Gate A verdicts) |
| I7 | The typed IR is internally consistent. | `nuni_recheck` | corpus |
| I8 | Results are independent of thread count. | none | `threads=1` vs `threads=24` on corpus |
| I9 | Recovery locality (below). | none | mutation suite, per milestone |
| I10 | Interfaces are immutable after publication. | types (`Arc`, no interior mutability) | none |
| I11 | No `unsafe` outside `nuni_base` and `nuni_syntax::lex`. Each block has `// SAFETY:` and Miri coverage. | `#![deny(unsafe_code)]` elsewhere | `cargo miri test` |
| I12 | Symbol numeric order is never observable. | none | debug interner mode that assigns IDs from a seeded permutation: dumps and diagnostics are diffed across two seeds on the corpus |

**I9 definition.** A *local mutation* satisfies all of the following:
- it changes only tokens after the `=` of one top-level declaration's body;
- no mutated token lands in column 1;
- the token stream outside the declaration stays byte-identical after re-lexing.

Mutants that fail this check are discarded. After a local mutation, the diagnostics of every
declaration that does not transitively reference the mutated one must be unchanged, modulo
shifted spans.

## Verification strategy
| Oracle | Detects | From |
|---|---|---|
| Gate A on corpus, the annotation-stripped corpus and the negative suite | wrong verdicts and phases | M1 (one file), corpus M2 |
| Gate B (`.elmi` of the `rewrite-exposing` build) | wrong top-level and principal types | M1 slice, full M4 |
| Check R (`.elmo` of the pristine build) | wrong name binding, precedence and associativity where types coincide | M3 |
| `nuni_recheck` (I7) | wrong types below top level | M4 |
| Negative suite: elm-format `tests/test-files` (good and bad); hand-written cases per phase; mutants stratified by targeted phase, fixed by `(seed, count)` in `parity/negative.toml`, each judged by the oracle. Sanity rule: at least 15% of mutants land in each targeted phase | over- and under-acceptance, layout permissiveness | M2, grows each milestone |
| Conformance tests, including oracle-checked NUL-in-comment and bare-CR column cases (M1), and a patterns-plus-bad-`main` case expecting `reject patterns` (M5, when both phases exist) | spec ≠ code ≠ oracle | M1 |
| Recovery locality (I9) | cascading recovery | syntax M2, names M3, types M4, all M5 |
| Determinism (I8) and symbol-order (I12) | scheduling or interning-order leaks | M3 |
| Driver robustness test: cycles, missing imports, an injected panic, under a timeout | hangs | M3 |
| Spottt/elm-compiler (informational) | second opinion | M4 |

Fuzz targets each have a short budget, run after every change, and a long budget, run at
milestone close and in /harden. Every target runs its work on a 64 MiB-stack thread.

| Target | Short | Long |
|---|---|---|
| `lex_roundtrip` (I1) | 30 s | 1 h |
| `lex_simd_vs_scalar` (I4) | 30 s | 1 h |
| `parse_roundtrip_wellformed` (I2, I3, I5) | 60 s | 2 h |
| `analyze_no_panic` (I5, I6), against fixed elm/core interfaces | 60 s | 2 h |

Oracle-driven mutation fuzzing runs offline for 30 minutes at each milestone close. Any
disagreement it finds is appended to the negative suite.

## Performance workloads & targets
- **Workloads by size.** Small: single conformance files and one 2k-line module. Typical: rtfeldman/elm-spa-example (about 5k lines). Large: NoRedInk/noredink-ui (about 3.0 MB) and dillonkearns/elm-pages (about 3.6 MB).
- **`mega`** is a pinned synthetic application of at least 150K lines, which the oracle must accept. It vendors non-kernel corpus packages as source directories, chosen greedily so that no two share a module name and none collides with an exposed module of a direct dependency. Each dependency is pinned to the newest version that satisfies every vendored package.
- **Gate projects** (in `parity/bench.toml`): noredink-ui, elm-pages and `mega`. elm-spa-example is reported but not gated (user, LOCKED).
- **Adversarial workloads:** nesting 500 deep; a single 10 MB line; 100,000 chained definitions, each wrapping the previous one in `List`; an operator chain of 100,000 terms; 1,000 `else if` branches; a record of 5,000 fields; a small module unifying an imported 5,000-field alias 1,000 times; a `case` of 20,000 branches; exponential let-polymorphism 20 levels deep; 10,000 modules in a chain; 1,000 modules each importing one module of 10,000 values (cost per importer independent of the interface's size).

| Metric | Bar |
|---|---|
| Lex+CST throughput | ≥ 1M lines/s, also reported in MB/s, on one thread, in-memory input, corpus average, including file-local interning |
| Full check | ≥ 10x the fastest official release, measured as wall clock at default threads on both sides, with a warm page cache, `elm-stuff` deleted, package artifacts present, and nuni checking dependencies from source |
| Single-thread ratio | reported (`elm +RTS -N1` vs `nuni -j1`) |
| Peak RSS | below the fastest release |
| Adversarial workloads | linear or n log n; the exponential case stays within I5 |
| Tracked, not gated | M3: parse + canonicalize as a share of the 10x budget. M4: full-check ratio. Both logged in `docs/perf-log.md` |

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| D1 | Crates as in Components | single crate; one crate per pass | The boundaries enforce four things: syntax is free of semantics, recheck is independent, the harness is never linked, and the driver does no IO. Fewer crates keep build times down (Roc's lesson). | OPEN |
| D2 | Flat postorder CST, half-open token ranges | rowan green/red trees; preorder | Postorder makes wrapping free and construction O(n). Incremental reparsing is a non-goal. | OPEN |
| D3 | Trivia as tokens, plus a view of significant tokens | trivia attached to tokens | Lossless by construction; the parser never sees trivia. Doc comments are not trivia (M2). | OPEN |
| D4 | SIMD bitmask lexer with a scalar twin | scalar only; SIMD only for strings and comments | Every trick in the book (user); the twin serves as its oracle. Rule: if lexing is under 15% of lex+parse at M2 close, keep SIMD only for comment and string scanning. Applied at M2 close: lexing is 81% of lex+parse on the corpus, so the SIMD lexer stays; its cost is per-token bookkeeping, not the scans. | OPEN |
| D5 | Precedence resolved in canonicalize; HIR spines walked iteratively | precedence in the parser; n-ary HIR nodes | Precedence comes from imports, as in Elm. Iterative walks keep binary nodes simple for the backend. | OPEN |
| D6 | Direct level-based inference, no constraint tree | Elm-style generate-then-solve | Nothing to allocate for constraints; the canonical literature. Error regions are only a metric. | OPEN |
| D7 | One hash-consed `TypeTable`, also used for interfaces | separate representations for interface types | O(1) equality; one conversion fewer. | OPEN |
| D8 | Deterministic interner: local tables merged in phase 2 | sharded concurrent interner | Determinism (I8, I12); no locks after phase 2. | OPEN |
| D9 | Own scheduler on `std::thread::scope` | rayon | Coarse units, std-only, `catch_unwind` per module, deterministic. | OPEN |
| D10 | Frontend is std-only | hashbrown, rayon, bumpalo | Full control of layout; no dependency builds. | OPEN |
| D11 | Maranget usefulness | decision-tree compilation | Elm uses it; it is canonical; the backend's trees are designed later. | OPEN |
| D12 | Types from `.elmi` of the `exposing (..)` rewrite; verdicts from pristine | `--docs`, repl | `--docs` needs doc comments (verified in /shape). The rewrite can cause ambiguity elsewhere, so per-module rewrite is the fallback. | LOCKED (brief) |
| D13 | Parity record JSONL plus a normalized type grammar, derived from raw cached output | structural `Can.Type` comparison; caching derived records | One comparator; nothing goes stale. | OPEN |
| D14 | Spec in Markdown, W3C EBNF, KaTeX | LaTeX; Ott or a mechanized spec | Renders on GitHub; mechanizing is out of scope (user). | OPEN |
| D15 | Pinned nightly; Polonius | stable | User. | LOCKED |
| D16 | `InterfacesOnly` retention; tokens and CST freed after lowering | keep everything | Memory gate. | OPEN |
| D17 | Depth limit 512 on 64 MiB-stack threads; recursive descent elsewhere | explicit stack everywhere | Simple code with a stack that has headroom. | OPEN |
| D18 | Check R from `.elmo` | hand-written `expect-resolved` matrix only | An oracle beats self-checks for the backend's contract. Rule: if `.elmo` `Opt.Expr` decoding is not done at M3 close, fall back to the exhaustive operator-pair matrix in conformance tests and carry `.elmo` into M4. | OPEN |
| D19 | `Imports` phase; `main` checked in every module | fold imports into names; check `main` only at roots | Matches Elm's error classes and evaluation order (verified). | OPEN |

## Delegated decisions
| Decision | Milestone | Constraints |
|---|---|---|
| `TokenKind` and `SyntaxKind` sets; the lexer's bitmask classes | M2 | `u8` / `u16`; documented in the grammar chapter |
| Recovery heuristics beyond the column-1 sync point | M2 | I9 |
| Unicode identifier tables (GHC `Data.Char` of 0.19.1's build) | M2 | generated by a committed script; differential test over all code points against the oracle |
| Interner internals, including whether the phase-2 merge is sharded in parallel | M3 (moved from M2: sema has no real cost before M3) | deterministic, lock-free resolve, I12; parallelize the merge if the profile shows it above 5% of a cold check |
| `elm_compat` rule list (kernel imports, `main`) | M3, M5 | each rule has a `DiagCode`. The port and effect rules are Syntax rules owned by the parser since M2 (`ParseOptions`) |
| Union-find encoding and layout | M4 | flat arrays, no per-variable allocation, I5 |
| Pattern-matrix representation | M5 | Maranget |
| Mutation operators per phase | M2 | the 15% sanity rule |
| Harness crates; verdict method per module | M1 | see Risks |
| CLI dump formats | M2–M4 | documented in `--help`, plus `--json` |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| `.elmo` `Opt.Expr` differs systematically from a source-level reading: generated port encoders and decoders, `VarEnum`/`VarBox` constructors, effect managers. | The M3 plan starts by decoding elm-spa-example plus one port module and diffing them by hand against a canonical reading. Each systematic difference becomes a `normalize` rule before Check R gates anything. |
| `.elmi` and `.elmo` formats (Haskell `Data.Binary`) are hard to decode, or differ by version. | M1 decodes `.elmi` for 0.19.1 first. If 0.19.2 or 0.19.3 differ, decode each version, or take types from 0.19.1 and only verdicts from the others. |
| Verdicts per module are ambiguous: which modules compiled, which were blocked. | Settled in M1: one `elm make` listing every module path. A report entry means reject, else an `.elmi` means accept, else blocked; a cycle is project-level (pinned by an oracle test). |
| Low corpus yield. | M2 reports it. Below 80%, investigate the top causes before M3. Kernel packages are compared against `artifacts.dat`. |
| 10x is missed. | M2 profiles the oracle; M3 and M4 track nuni. If M4's ratio is under 10x and less than 2x headroom remains, the M6 plan starts with: interface instantiation, allocation in inference, then scheduling. The gate stays. |
| Type normalization disagrees legitimately. | Aliases are expanded and variables renumbered; any remaining known difference becomes a `normalize` ledger rule with a test. |
| The spec lags behind the code. | A rule is done only with tests; `spec-coverage` runs at every milestone close, and each milestone's acceptance includes its chapters. |
| A nightly regression. | The toolchain is pinned; bumping it is a commit that runs the full gate. |
| elm/core quirks (`effect module`, `Elm.Kernel.*`, `infix right 5 (::) = cons`). | Isolated in `elm_compat`; M3's acceptance includes elm/core, json, html, browser and virtual-dom. |
| `~/.elm` lacks packages, such as elm/browser. | `nuni_elm_project` honors `ELM_HOME`. Tests point it at the harness's pre-filled `ELM_HOME`. |

## Milestones
Brief scenarios: S1 inspect, S2 prove parity, S3 check a project, S4 benchmark, S5 survive
garbage, S6 look up a rule.

### M1 — Vertical slice and the oracle
- **Goal.** One module goes through every stage and is compared against the oracle. This
  settles `.elmi` decoding first.
- **Works end to end.** For a module with only literal and simple lambda definitions (`x = 1`,
  `f a = a`):
  - `nuni dump tokens|cst|types` works;
  - `nuni_parity run --project <dir>` runs elm 0.19.1 offline in an isolated `ELM_HOME`,
    caches the raw output, decodes the `.elmi`, writes both parity records, and reports a
    match.
- **Builds.**
  - Skeletons of every crate; the minimal pipeline for that subset.
  - The parity record format and the normalized-type printer, parser and comparator.
  - The 0.19.1 `.elmi` decoder.
  - The oracle runner and cache.
  - Conformance runner v0; the spec skeleton.
- **Acceptance.**
  - The decoder reads elm/core 1.0.5's `artifacts.dat` and prints every exposed type. Twenty
    hand-checked signatures match the elm/core docs.
  - `x = 1` normalizes to `number0`.
  - Three conformance tests pass against nuni and the oracle.
  - The verdict method is decided and written into the M2 plan.
  - `cargo test` passes.
- **Status:** done (milestone-1).

### M2 — Lossless syntax at speed
- **Goal.** The full 0.19.1 syntax except GLSL: lossless, recovering, at target speed. The corpus exists.
- **Acceptance.**
  - I1–I5 hold under the short and long fuzz budgets.
  - The whole corpus round-trips.
  - Gate A is 100% for syntax on the corpus and the syntax negative suite.
  - I9 holds for syntax diagnostics.
  - Lex+CST runs at 1M lines/s or more.
  - The corpus manifest is committed and its yield reported.
  - The oracle's phase profile is logged.
  - Spec chapters on lexical structure, layout and grammar are written, with tests.
  - S1 (tokens, CST) and S5 pass.
- **Status:** done (milestone-2).

### M3 — Modules, imports, names, parallel driver
- **Goal.** Projects load and canonicalize in parallel, and import and name errors match the oracle.
- **Acceptance.**
  - `nuni check` runs on an `elm.json` app (S3, the names part).
  - Gate A is 100% for syntax, imports and names.
  - Check R passes, or the D18 fallback is in place.
  - elm/core, json, html, browser and virtual-dom canonicalize.
  - I8, I12, I9 for names, and the driver robustness test all pass.
  - The share of the speed budget is logged.
  - Spec chapters on modules, imports, names and scope are written.
- **Status:** done (milestone-3).

### M4 — Types and the typed IR
- **Goal.** Inference with full type parity and a verified typed IR.
- **Acceptance.**
  - Gate B is 100% on the corpus and the stripped corpus.
  - Gate A is 100% through the types phase.
  - Recheck passes on every accepted module.
  - The ledger is seeded, with tests.
  - I9 holds for types.
  - `nuni dump types` shows every definition and expression (S1).
  - The full-check ratio is logged.
  - The spec chapter on types and inference, with the inference rules, is written.
- **Status:** planned.

### M5 — Exhaustiveness, `main`, recovery
- **Goal.** All phases checked, and recovery locality.
- **Acceptance.**
  - Gate A is 100% over all phases on the corpus and the full negative suite (S2 clean).
  - I9 holds over all phases.
  - A file with several independent errors, including a syntax error, reports all of them (S3).
  - Error-position metrics are reported.
  - Spec chapters on patterns and evaluation, and the diagnostics appendix, are written.
  - `spec-coverage` passes (S6).
- **Status:** planned.

### M6 — Speed and memory gates
- **Goal.** Meet the performance bars.
- **Acceptance.**
  - `nuni_parity bench` (S4) shows at least 10x the fastest release on every gate project, with peak RSS below it.
  - Adversarial workloads stay within bounds.
  - Every earlier gate still passes.
- **Status:** planned.

## Review history
- Round 1 (5 lenses): 22 blockers raised, 15 distinct; all fixed, 6 cuts, 0 rejected, 1 ASK. Main changes: indexable interfaces; deterministic interner (I12); postorder CST; `Imports` phase and per-package scopes; iterative spines and I5; a driver that cannot hang; Check R; I9 defined; raw content-addressed oracle cache; `main` checked everywhere; NUL and CR facts; speed tracked from M3.
- Round 2: 8 new blockers, 6 distinct. All fixed: phase order back to `Patterns < Main` (evaluation order); interface instantiation preserves sharing; when names are interned; a project-level Gate A rule for cycles; a type-depth limit; the invocation in the cache key.
- Closing check (DRY-RUN): 5 blockers, all fixed. Verdict precedence (own syntax > own imports > cycle > blocked > internal/limit > reject > accept) and milestone projection; per-file `NameSyms` handoff; `Diagnostic.kind`; a `.elmo`-compatible Check R digest; append-only interner after phase 3. 3 cuts applied.
- ASK 1 answered: the small app is reported, not gated.
- M1 planning: the toolchain pin is corrected to `nightly-2026-11-04` (the verified build 708c94ef0; `nightly-2026-11-03` is 1c3a65069). The elm SHA-256 is of the unzipped binary.
- M1 checkpoint 4: the verdict-method risk is settled (method (b), one invocation for all modules); the Risks row is updated.
- M1 checkpoint 6: the patterns-plus-bad-`main` conformance case moves to M5, because neither phase exists in the M1 subset.
- M1 close: `ModuleSource` gains `in_source_dir` (evidence: Elm 0.19.1 rejects a headerless module in a source directory as MODULE NAME MISSING but accepts a standalone headerless file; `builder/src/Build.hs`, `LInside` vs `LOutside`). Found by the milestone 1 acceptance tester.
- M2 planning: doc comments are significant (D3); `sig_col` is a `u16` column plus a position bit; the projection covers `blocked`, `project-error` and later-phase nuni limits; the port and effect rules move into the parser; `unfetchable`, the committed registry snapshot and the corpus source path; SHA-1 for zipballs; the merge decision moves to M3. Evidence: elm 0.19.1 `Parse/Space.hs`, `Parse/Primitives.hs`, `Build.hs:574-585`, and the M2 staging spikes.
- M3 planning: `Options.through` and the richer `ProjectResult` (a dependency rejected at Types before M4 would block every importer; the harness needs each module's imports); the Check R digest made order-free (`.elmo` reorders fields, `let`s and `case` branches); dependencies load from an explicit packages root (the corpus sources are not in an `ELM_HOME`). Evidence: the M3 plan review and `AST/Optimized.hs`.
- M2 close: I5's CST depth is enforced on the tree (a post-parse height pass), not only by the parser's recursion counter, which wrapper nodes and the iterative `r.a.b` wrap escaped; D4 applied (SIMD kept); a file that is not UTF-8 is a Syntax error, as elm refuses it. Evidence: the CP7 review's 2,557-deep tree without `Limit`, `bench parse`, the M2 acceptance tester.
- M3 CP3: verdict rules 2 and 3 swapped (a cycle member with import errors is a project error: Elm checks cycles first, `tests/conformance/imports/cycle-and-missing`); a shadowed module is `Blocked`.
- M3 close: an adversarial workload of many importers of one large interface (the import scope was O(importers × interface size) and no workload had more than one user module; perf-log guard audit B1/B2); a shadowed module stays `Blocked` for parity but the CLI reports it as `not compiled` and leaves the exit code alone (elm make succeeds), and the built project's elm.json must list what `Outline.hs` requires. Evidence: the guard audit's `mm-both` scaling and the M3 acceptance tester.
- M4 planning: the typed IR gains `local_type`, `local_quant` and a quantifier pool (recheck must check `let` generalization and every local); records are canonical and the record type on access/update nodes is derived; `TypeTable` is read through a view; a fourth oracle variant, `stripped-rewrite`, keeps D12 (stripped verdicts from a build without the rewrite). Evidence: the M4 plan's round-1 review.
- M4 CP2 review: I6 restated. "No diagnostic involves a type containing `Error`" cannot hold: Elm also reports a later mismatch against a type poisoned by an earlier one, so the invariant is that unification never fails at `Error`, checked per form by tests; the debug assertion is dropped.
- M4 CP6: the corpus check reads the ledger (rules keyed by entry id, applied to corpus mismatches; a crashed oracle build recorded in the manifest), so corpus exceptions are ledgered as the conformance ones are. Evidence: Elm's recursive-group solver bug (elm/compiler#2274) and its crashes on unannotated code, both met on the corpus.
- blueprint final
