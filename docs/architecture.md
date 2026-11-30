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

**A self-sufficient suite** (LOCKED, owner; M4–M7, D20): after parity and the formatter, the harness and corpus are deleted, and nuni's own lean suite must catch without an oracle what the oracle caught.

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
- **The elegance phase is a migration of a working system** (owner, 2026-11-29: the best
  foundations possible for everything in `docs/`, no line unvisited). Milestones E1–E8 are its
  steps (`docs/architecture-review.md`, Target and migration): each leaves nuni working, with
  Gate A and every earlier gate unchanged and, from E1 on, the self-snapshot (D21) **clean**:
  identical to the last recorded baseline except for the changes the milestone states. Gate A's
  inputs are pinned: the negative suite's generated mutants match their E1 digest manifest
  (`(operator, seed, index) → digest`), so no change to `mutate`, the rng or the CST walk can
  swap the suite silently; a changed mutant is a stated change. Wall-clock ratios may drop and
  are not gated; scaling by instruction counts (`perf/scaling.sh`) and peak RSS below the
  fastest release stay gated at every E close.

## Current state
Parity is done: M1–M6 are tagged `milestone-1`…`6`; `docs/architecture-review.md` (at
`milestone-6`) is the as-built map and the source of E1–E8; `docs/status.md` says where work is.

Facts verified in elm/compiler 0.19.1 that the design relies on are listed in the M1 plan
("Facts verified").

## Components
A Cargo workspace. A crate exists only where its boundary enforces something.

| Crate | Responsibility | Must not |
|---|---|---|
| `nuni_base` | Byte spans, IDs, symbol interner, diagnostics, a fast hasher, index vectors, the one strongly-connected-components function | know any syntax |
| `nuni_syntax` | lexer, lossless CST, recovering parser, printer, typed AST views | resolve names or see other modules. Its only dependency is `nuni_base`, so the future formatter carries no semantics |
| `nuni_ir` | data definitions: HIR, type table, schemes, typed IR, `Interface`; and the algorithms on them that several crates need: type construction (`builder`), alias classes, the bounded type renderer; and the port and flags payload rule (`elm_compat`, parity scaffolding, deleted with it) | hold phase logic. It is the contract for sema, recheck and the backend |
| `nuni_canon` (from M5) | default imports, canonicalization (syntax to HIR), the Names rules | do IO, or see other modules except through `Interface` |
| `nuni_types` (from M5) | inference, exhaustiveness, the `main` checks (`elm_compat`), interface extraction, over HIR | depend on `nuni_syntax` (inference sees no syntax; owner, enforced by the crate graph), do IO |
| `nuni_recheck` | independently verifies a typed IR | depend on `nuni_canon` or `nuni_types` (enforced by the crate graph) |
| `nuni_driver` | import graph, parallel scheduling, results; a pure function from in-memory `Project` to results | touch filesystem, network or `elm.json` |
| `nuni_elm_project` (scaffolding, std-only) | reads `elm.json`, `$ELM_HOME` (default `~/.elm`) and source dirs, and builds a `Project` | be a dependency of any frontend crate |
| `nuni` (bin) | `dump`, `check` | contain semantics |
| `nuni_suite` (lib, `publish = false`, std-only; from M4) | what outlives the harness: the test-header format and its writer (`freeze`, `bless`), the nuni-against-header runner, the normalized-type printer, parser and comparator, type and digest extraction, the oracle-free checks' drivers (recheck, I8/I12: it may depend on `nuni_recheck`), the self-snapshot recorder (E1), the bank's generators, and a test-project loader (Conformance tests, "Loader") | use `nuni_elm_project`, dependency solving or `ELM_HOME`; `nuni_parity` may depend on it, never the reverse |
| `nuni_parity` (bin, `publish = false`) | corpus manifest, fetcher and solver; oracle runner and cache; `.elmi`/`.elmo` decoders; ledger; report; conformance runner; spec coverage; mutants; `bench` | be a dependency of any library crate |
| `fuzz/` | cargo-fuzz targets | — |

The frontend crates and the CLI use `std` only. `nuni_parity` may use crates for HTTP, zip,
JSON, SHA-1 and SHA-256, and `nix` for a child's resource usage (`bench`'s peak RSS, M6-D3:
a safe API where `wait4` would need `unsafe`).

## Interfaces
Signatures are shapes only. Private names are left to the milestones.

**`nuni_base`**
- `Span { file: FileId(u32), start: u32, end: u32 }`, as byte offsets.
- `LineIndex`, built per file from newline and comment ranges that the lexer supplies, converts a
  span to (line, Elm column) for parity and to UTF-16 for a future LSP. An Elm column counts
  code points, except that `\r` outside comments adds nothing.
- `Diagnostic { kind: Error | Limit | Internal | Note, phase: Phase, code: DiagCode, primary: Span, labels: Vec<(Span, String)>, message: String }`.
  A `Note` explains a verdict the import graph decided and decides nothing: no verdict rule,
  first-error metric or exit rule counts it (from E7: `IMPORT_CYCLE` on each cycle member's
  import of the next member, and `BLOCKED_BY` on an importer's import of the failed module,
  both phase Imports, codes 2xxx; a shadowed module stays without diagnostics, as in Elm).
  `phase` is the phase that was running when the diagnostic was raised.
  `Phase` is totally ordered: `Syntax < Imports < Names < Types < Patterns < Main`, which is
  the order in which Elm runs its phases. `DiagCode` is a stable `u16`, documented in the spec appendix.

**`nuni_syntax`**
- `SourceText::new(Vec<u8>) -> Result<SourceText, TooLarge>` refuses inputs of 4 GiB or more,
  and pads the buffer with 64 zero bytes.
- `lex(&SourceText, FileId) -> Lexed` (tokens, the file-local interner, `NameSyms`, the
  lexical diagnostics).
- `parse(Lexed, FileId, ParseOptions { kernel: bool, package: bool }) -> (SyntaxTree,
  LocalInterner)` never fails, and the tree carries its syntax diagnostics.
- `SyntaxTree::print(&self, src: &[u8]) -> Vec<u8>` (the token concatenation; I2).
- Typed views (`ast::Module`, `ast::LetExpr`, …) are `Copy` pairs of `&SyntaxTree` and a
  `NodeId`. From E4,
  every kind's token and child slots are declared in one shape table in `nuni_syntax`, the
  accessors are written against it, and a test holds the parser to it. Semantic consumers
  (canonicalization, the driver, the fuzz target) read the CST only through accessors;
  whole-tree consumers (`dump cst`, the printer, `mutate`, the formatter) use one public,
  non-allocating generic child walk (E4); `SyntaxTree::children` becomes crate-private once
  no consumer calls it (E5).

**`nuni_canon`** and **`nuni_types`** (one crate, `nuni_sema`, until M5; the driver calls
both in turn)
- `nuni_canon::default_imports(package) -> &[ImportSpec]` is empty for elm/core. The driver
  uses it to build the graph and canonicalization uses it to resolve names, so the two agree.
- `nuni_canon::canonicalize(&ModuleInput) -> (Hir, Vec<Diagnostic>)`. `ModuleInput` carries
  the module ID, its file and canonical name, whether its package is a kernel package,
  `&SyntaxTree`, the source bytes, the session interner, its default imports and its
  resolved imports (`nuni_ir::Import`: a `ModuleId` and its interface, in the driver's order;
  the importing module's own name-to-`ModuleId` map comes from the driver, already resolved
  per package scope).
- `nuni_types::check(Hir, Vec<Diagnostic>, &TypesInput) -> ModuleOutput`: the HIR and
  canonicalization's diagnostics, which come first in the output (an error among them also
  means a Patterns check out of budget ends without a `Limit`). `TypesInput` carries the
  module ID, file, canonical name, interner, the same imports, the session's field rank (every
  session symbol ordered by string, computed after the phase-2 merge and extended after every
  later merge) and `through`.
- From E2, the driver has one per-module path: `analyze_module` composes canonicalization and
  types, and the scheduler calls it. Callers outside the pool (the fuzz target, the pipeline
  tests, later the LSP) start from source bytes and a session built from prebuilt interfaces
  by name and a package scope; the driver's own job builder resolves the imports and merges
  the module's local table (the append-only merge Symbols reserves), so import resolution and
  merging exist once. The field rank belongs to the session; the job builder computes it for
  each call's own copy of the session interner (a call never changes the session); a debug assertion that it covers every field arrives with the builder
  (E2).
- `ModuleOutput { interface: Arc<Interface>, typed: TypedIr, diagnostics }`. An interface is
  always produced, and erroneous parts carry the poison type `Error`.
- Type construction from annotations (`nuni_ir::builder`) and the port and flags payload rule
  (`nuni_ir::elm_compat`, parity scaffolding) are shared by both.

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
  (M3), and `timings: Vec<PhaseTime { name, wall, busy, threads }>` per phase (M6; the only
  field that varies between runs).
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
  - Until E4, which removes the SIMD scans (D4): one lexer with plain scans remains, and I4,
    its fuzz target and `lex_scalar` go with them.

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
- **Retention:** in `check` mode a module's `Tokens` and `SyntaxTree` are freed when the
  results are assembled (D16); the `SourceText` and `LineIndex` are kept for diagnostics.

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
    The CST `NodeId` is recoverable only while the tree is retained (`dump`);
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
    session field rank; never symbol order, I12). A failed unification reports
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
`Interface { module: ModuleId, canonical: "pkg:Mod.Name", values: Vec<IValue { name, scheme, exposed }>, ctors: Vec<ICtor { name, union, tag, args: Vec<TypeId> }>, unions: Vec<IUnion { name, params, ctors, visibility: Open|Closed|Private }>, aliases: Vec<IAlias>, binops: Vec<IBinop { name, func, assoc, prec }>, by_name: sorted Vec<(Symbol, ItemRef)>, types: Arc<TypeTable>, quants: Vec<_> }` (schemes' quantifiers in one pool).
- `values` holds every top-level value, private ones included, in the home module's definition
  order, then ports and effect functions.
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
- **Check R** compares `resolved` per top-level definition: a source-form-independent digest of
  the globals and operator trees each definition references, specified in the M3 plan (Check R,
  "Rules both sides follow").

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
- `nuni_suite` owns the single printer, parser and comparator. A property test checks that
  parse after print is the identity.

### Oracle cache and corpus manifest
Harness-internal formats, deleted with it: specified in the M2 plan ("Oracle cache and corpus
manifest").

### Deviations ledger (committed: `parity/ledger.toml`)
- **Entry fields:** `id`, `kind`, `versions`, `description`, and `test` (a conformance test path).
  - `kind` is one of `normalize` (adjusts oracle output), `adopt-fix` (prefer a later release), `decline-bug` (no release is right) or `exclude`.
- Each rule is implemented in harness code keyed by `id`, and the report counts how often it fires.
- **Seeds:** `elm-0.19.2-zero-based-regions` (normalize), plus fixes from the release notes and Zokka's `FIXED_BUGS.md`.

### Conformance tests (committed: `tests/conformance/**`)
- A test is either a single `.elm` file or a directory of modules, each of which may carry a
  header:
  ```
  -- nuni-test: <rule-id>[, <rule-id>]*                (conformance tests only)
  -- expect: accept | reject <phase> | blocked | project-error | limit
  -- expect-type: <def> : <normalized type>          (zero or more)
  -- expect-resolved: <def> = <resolution digest>     (zero or more)
  -- expect-region: <line>:<col>-<line>:<col>         (zero or one: the first error)
  -- ledger: <id>                                     (required if the oracle disagrees)
  -- regress: <ref>                                   (zero or more: the bug it reproduces)
  -- blessed: <decision>                              (required on a header `bless` changed)
  -- origin: nuni                                     (a test of a feature Elm lacks)
  ```
- A header is one block at the top of its module. Both sides compile the module with the block
  removed, and `expect-region` counts lines from the first line after it, so editing a header
  never changes the compiled input or the oracle's cache key (adopting this re-runs the oracle
  once over the conformance tests).
- A header starts at the module's first `-- nuni-test:` or `-- expect:` line; every module of a
  test may carry one (directory tests: each module's verdict and types). The runner checks the
  header against the oracle while one exists, and nuni against the header always (M4: today
  nuni is compared only with the oracle).
- `freeze` (in `nuni_parity`, writing through `nuni_suite`) writes the **reference** answer,
  the oracle after the ledger: into every module, `expect`, every top-level `expect-type` and
  `expect-resolved`, and `expect-region` only where nuni agrees with the oracle (a frozen region
  is compared exactly; regions stay a metric elsewhere). It leaves a ledgered test's lines
  untouched, and omits `expect-type` for a definition a ledger rule touches. It never removes or
  rewrites a frozen line: a frozen answer nuni no longer meets is a failure, changed only by
  `bless`.
- `bless` (LOCKED, owner) rewrites a header from nuni's own answers, after M7 only (before, a
  disagreement with the oracle is a ledger entry), and refuses without a `-- blessed:` line
  citing the `docs/elm-legacy-decisions.md` entry or language decision that changed the answer.
  Divergence is mostly additive (owner): frozen Elm answers keep passing; a test of a feature
  Elm lacks says `-- origin: nuni` and is written, not frozen.
- `regress: <ref>` names the bug a test reproduces: a review-log finding with its round
  (`M4-CP8-R2-B1`), a ledger id, or (M1–M3) the fixing commit's hash. Frontend bugs whose effect is a verdict, type or digest get such a test; others
  keep a Rust test marked `// regress: <ref>`; harness bugs are out of scope.
- **Program bank** (committed: `tests/bank/<generator>/<seed>-<n>/`): generated programs in this
  header format, single- and multi-module, annotated and not, produced by `nuni_suite`'s
  generators from recorded seeds and frozen; at most 5,000 programs and 20 MB. A generator is
  kept only if its programs spread over verdicts (at least 15% accepted and 15% rejected in its
  targeted phases); programs the oracle crashes on or a ledger rule touches are dropped.
- **Loader** (`nuni_suite`): reads `elm.json`'s `type`, `name`, `source-directories`,
  `exposed-modules` and dependency names (`dependencies`, or `direct` for an application); each
  dependency must be a prelude package at the prelude's version (a package's range admitting
  it), anything else is a load error. Until M7 every close checks it builds the same `Project`
  as `nuni_elm_project` for every test.
- **Prelude** (LOCKED, owner): elm/core 1.0.5 and elm/json 1.1.3 (the version the tests pin)
  sources, with their `src/Elm/Kernel/*.js` files, are committed under `tests/prelude/` as test
  fixtures, the one exception to "no Elm packages"; the suite compiles
  against them through `nuni_suite`'s loader, until nuni replaces its core (then `bless`).
- **Re-plants** (committed: `tests/replant/<ref>.patch`, from M4): when a frontend bug is
  fixed, a minimal patch against `crates/*/src` that reintroduces it, with the test that must
  then fail. Every milestone close checks each patch still applies and still fails its test,
  and refreshes it otherwise.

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
| Frozen suite (`nuni_suite`): conformance tests, the bank and regressions against their own headers, no oracle | regressions once the oracle is gone | M4 close, every close after |
| Self-snapshot (D21): everything nuni outputs (verdicts, every diagnostic, the CST dump, alias-preserving and per-expression types), keyed by module, span and a format-owned kind name, entries with equal keys as a multiset; a type entry being a bounded rendering plus a structural digest memoized per type (linear in distinct types, naming by string, no ID numbers); over the corpus, stripped corpus, negative suite, conformance, bank, a frozen copy of the `analyze_no_panic` and `parse_roundtrip_wellformed` corpora taken at E1 (input hashes in the manifest; recorded as one-module applications over the prelude through `check`; new fuzz finds join only by a re-record), the CLI's listing and exit code per project (from E2) and the adversarial workloads just past each limit; recorded under `Retain::TypedIr` with `InterfacesOnly` required identical in verdicts and diagnostics; corpus and fuzz by digest per module, the rest in full | any output change Elm cannot see: diagnostics, limits and their places, inner and alias-preserving types, recovery trees, the production retention path | E1 |
| The gate profile (release with debug assertions and overflow checks) for the corpus and negative runs | the internal invariants on real inputs | E1 |
| Shape conformance: the parser's output against the declared node shapes, on conformance, the bank, the corpus, the negative suite and the fuzz corpus, and inside `parse_roundtrip_wellformed` | parser and consumer drift, recovery trees included | E4 |
| Module purity: every conformance and bank module checked in a fresh session holding only its import closure, its snapshot entries compared by string with the full run | dependence on unrelated modules (the LSP property) | E2 |

**Self-sufficient suite.** Four layers outlive the harness:
1. Oracle-free checks (recheck I7, I9, I8/I12, fuzz, round-trips, limits, the annotated-versus-
   stripped instance check), rehomed from corpus inputs to the bank, the conformance tests and
   the prelude by M7. They stay valid when nuni diverges, so new verification goes here first.
2. Frozen headers on conformance tests and the bank.
3. Regressions (`regress:`); each milestone close backfills its own bugs from the review rounds
   and Lessons (M1–M3's, at M5, from the Lessons and commit messages).
4. Gates at M7: every re-plant patch fails its recorded test (frozen, or a `// regress:` Rust
   test that builds without `nuni_parity`, which M7 also runs); and seeded mutants of
   `nuni_syntax`, `nuni_canon`, `nuni_types` and `nuni_driver` are run against everything on harness inputs
   (the oracle gates on cached output, and the oracle-free checks on the corpus) and against
   all four layers on suite inputs: the second must kill every mutant the first kills (a miss
   adds a test; the M7 plan fixes the mutant count, time cap and seed). Performance keeps
   the adversarial workloads and a bank-built project of `mega`'s size, with absolute
   baselines from the last oracle-era `bench` on the reference machine (Constraints).

The spec-coverage gate applies to the Elm phase only.

Fuzz targets each have a short budget, run after every change, and a long budget, run at
milestone close and in /harden. In the elegance phase (owner, 2026-11-29) a close runs the long
budget only for targets over code the milestone changed (lexer and parser targets at E4,
`analyze_no_panic` at E5 and E6) and every target at E8; other targets get 10 minutes, since
the self-snapshot already checks the code a milestone leaves alone. Every target runs its work on a 64 MiB-stack thread.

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
| D1 | Crates as in Components | single crate; one crate per pass | The boundaries enforce five things: syntax is free of semantics, inference is free of syntax (M5, owner: `nuni_canon` / `nuni_types` replace `nuni_sema`), recheck is independent, the harness is never linked, and the driver does no IO. Fewer crates keep build times down (Roc's lesson). | OPEN |
| D2 | Flat postorder CST, half-open token ranges | rowan green/red trees; preorder | Postorder makes wrapping free and construction O(n). Incremental reparsing is a non-goal. | OPEN |
| D3 | Trivia as tokens, plus a view of significant tokens | trivia attached to tokens | Lossless by construction; the parser never sees trivia. Doc comments are not trivia (M2). | OPEN |
| D4 | SIMD bitmask lexer with a scalar twin | scalar only; SIMD only for strings and comments | Every trick in the book (user); the twin serves as its oracle. Rule: if lexing is under 15% of lex+parse at M2 close, keep SIMD only for comment and string scanning. Applied at M2 close: lexing is 81% of lex+parse on the corpus, so the SIMD lexer stays; its cost is per-token bookkeeping, not the scans. Superseded 2026-11-29 (owner: "only one should survive"): the scans save 3% (perf-log, M2 CP3), short runs of 1–8 bytes; E4 keeps the scalar scans and removes `simd.rs`, the `Scan` generic, I4 and `portable_simd` (the crates' only nightly feature). A faster lexer later is a redesign measured against this one, not a twin. | OPEN |
| D5 | Precedence resolved in canonicalize; HIR spines walked iteratively | precedence in the parser; n-ary HIR nodes | Precedence comes from imports, as in Elm. Iterative walks keep binary nodes simple for the backend. | OPEN |
| D6 | Direct level-based inference, no constraint tree | Elm-style generate-then-solve | Nothing to allocate for constraints; the canonical literature. Error regions are only a metric. | OPEN |
| D7 | One hash-consed `TypeTable`, also used for interfaces | separate representations for interface types | O(1) equality; one conversion fewer. | OPEN |
| D8 | Deterministic interner: local tables merged in phase 2 (until the first performance pass: Risks) | sharded concurrent interner | Determinism (I8, I12); no locks after phase 2. | OPEN |
| D9 | Own scheduler on `std::thread::scope` | rayon | Coarse units, std-only, `catch_unwind` per module, deterministic. | OPEN |
| D10 | Frontend is std-only | hashbrown, rayon, bumpalo | Full control of layout; no dependency builds. | OPEN |
| D11 | Maranget usefulness | decision-tree compilation | Elm uses it; it is canonical; the backend's trees are designed later. | OPEN |
| D12 | Types from `.elmi` of the `exposing (..)` rewrite; verdicts from pristine | `--docs`, repl | `--docs` needs doc comments (verified in /shape). The rewrite can cause ambiguity elsewhere, so per-module rewrite is the fallback. | LOCKED (brief) |
| D13 | Parity record JSONL plus a normalized type grammar, derived from raw cached output | structural `Can.Type` comparison; caching derived records | One comparator; nothing goes stale. | OPEN |
| D14 | Spec in Markdown, W3C EBNF, KaTeX | LaTeX; Ott or a mechanized spec | Renders on GitHub; mechanizing is out of scope (user). | OPEN |
| D15 | Pinned nightly; Polonius | stable | User. | LOCKED |
| D16 | `InterfacesOnly` retention: the typed IR freed by the analysis worker, the CST when results are assembled | keep everything | Memory gate (M6: 15–40x below the releases). | OPEN |
| D17 | Depth limit 512 on 64 MiB-stack threads; recursive descent elsewhere | explicit stack everywhere | Simple code with a stack that has headroom. | OPEN |
| D18 | Check R from `.elmo` | hand-written `expect-resolved` matrix only | An oracle beats self-checks for the backend's contract. Rule: if `.elmo` `Opt.Expr` decoding is not done at M3 close, fall back to the exhaustive operator-pair matrix in conformance tests and carry `.elmo` into M4. | OPEN |
| D19 | `Imports` phase; `main` checked in every module | fold imports into names; check `main` only at roots | Matches Elm's error classes and evaluation order (verified). | OPEN |
| D21 | The elegance phase is gated by a self-snapshot of nuni's whole output, with a committed manifest (baseline commit, recorder version, one digest per input set, project and module); the full parts are cached under a key that includes the baseline commit; the baseline is E1's first recorder commit (output-neutral, so its output is `milestone-6`'s) and its full output is stored; a re-record is a commit of its own naming the milestone's stated change; a commit changes the recorder's format or classes, or the frontend's behaviour, never both: a frontend commit may adapt the recorder's code when its output stays identical and the committed planted changes still report; a mismatch is shown against the stored baseline output | rely on the Elm gates; a committed golden corpus | Elm's gates see only verdicts, phases, top-level types and first regions (`bb05a2d` changed a `Limit`'s place unseen). E1 shows each class of change (a message, an inner type, an alias-preserving type, a `Limit`'s place, a verdict, a recovery tree) is reported. | OPEN |
| D22 | A hand-written node-shape table with accessors | an ungrammar-style generator; no table | One contract for canonicalization, the formatter, the grammars and LSP; a generator waits until divergence churns the grammar. | OPEN |
| D23 | One `messages` module per phase crate owning its wording; type rendering stays `nuni_ir`'s bounded renderer, the message bounds and `show_pair` move to `nuni_types::messages` | a `Problem` enum per code rendered by one crate | `Diagnostic` already carries kind, phase, code and span as data; a typed payload cannot sit below `TypeTable` in `nuni_base`; the CLI must not depend on `nuni_types`. Order keeps breaking ties on rendered text (I12). | OPEN |
| D20 | A self-sufficient suite in `nuni_suite`: oracle-free checks, frozen headers, a bank, regressions, re-plant and mutant gates; elm/core and elm/json vendored as fixtures; `bless` with a reason | keep the harness; an exhaustive rule-per-clause suite; a corpus snapshot; a nuni stand-in core; fetching the prelude | Owner: no oracle and no exhaustive suite after parity. Layers, prelude, `bless`, the freeze step at every close and the gates are LOCKED; formats and bank size OPEN until M7, LOCKED after. | LOCKED (owner) |

## Risks & mitigations
Settled risks and delegated decisions are in the M1–M6 plans.
| Risk | Mitigation or decision rule |
|---|---|
| Type normalization disagrees legitimately. | Aliases are expanded and variables renumbered; any remaining known difference becomes a `normalize` ledger rule with a test. |
| The spec lags behind the code. | A rule is done only with tests; `spec-coverage` runs at every milestone close, and each milestone's acceptance includes its chapters. |
| A nightly regression. | The toolchain is pinned; bumping it is a commit that runs the full gate. |
| An LSP needs per-module incremental checking. | Not now: a full check is 34–49 ms (re-measured at E8); session-stable `ModuleId`s and item keys before incremental checking (`docs/architecture-review.md` D-2). |
| The overlap lever (the first performance pass) needs an append-only interner read during phase 1. | Symbol numbering may then depend on scheduling, kept unobservable by I12 and its seeded test; D8 is superseded when that pass begins (review D-1). |
| The frozen suite misses what the corpus caught. | The M7 mutant gate (Verification, layer 4); a regression reduced from corpus code is rewritten so no third-party code remains. |

## Milestones
Brief scenarios: S1 inspect, S2 prove parity, S3 check a project, S4 benchmark, S5 survive
garbage, S6 look up a rule.

### M1–M3 (done)
- M1 — Vertical slice and the oracle: one module through every stage, compared against the oracle. Done (milestone-1).
- M2 — Lossless syntax at speed: the full 0.19.1 syntax except GLSL, lossless and recovering, at target speed; the corpus. Done (milestone-2).
- M3 — Modules, imports, names, parallel driver: projects load and canonicalize in parallel; import and name errors and Check R match the oracle. Done (milestone-3).

### M4–M6 (done)
- M4 — Types and the typed IR: inference with full type parity and a verified typed IR. Done (milestone-4).
- M5 — Exhaustiveness, `main`, recovery: every phase checked, recovery locality, the bank. Done (milestone-5).
- M6 — Speed and memory gates: `nuni_parity bench`; closed at 8.7x / 8.2x / 18.1x by the owner's decision, memory 15–40x below every release. Done (milestone-6).

Every E milestone closes with: Gate A and the other parity gates unchanged, the snapshot
clean, the mutant manifest matched, re-plants applying (a refreshed patch shown to bring back
the original mechanism; a retired one listed in `tests/replant/README.md`), `perf/scaling.sh`
and peak RSS within their bars, and a line pass of every file it touches.

### E1 — The safety net
- **Goal.** A behaviour change can be told apart from a rewrite. No output changes.
- **Acceptance.** The recorder and manifest (D21), its baseline equal in output to
  `milestone-6`, its size measured on noredink-ui and the type-depth workload before the format
  is fixed (decision rule: if the corpus's full output would pass 1 GiB, the corpus is kept as
  digests and drill-down regenerates from the baseline commit); a planted change of each class,
  committed as a patch, reported on the digests and the full parts; the mutant manifest;
  the crate-graph test allowing `nuni_suite` → `nuni_recheck`; the gate profile running the corpus and negative checks with debug assertions and
  overflow checks; black-box tests for the re-plants behind internal APIs where an output shows the
  bug (four of six; the exceptions and why in `tests/replant/README.md`); `nuni_suite` running
  recheck and the I8/I12 comparison on conformance and the bank.
- **Status:** done (milestone-E1).

### E2 — Seams
- **Goal.** One per-module path, before the crates are reworked one by one.
- **Acceptance.** The per-module path and job builders (Interfaces, canon/types); the fuzz target
  and the pipeline tests (moved from `nuni_types` to `nuni_driver/tests`; `nuni_types` loses its
  dev-dependencies on syntax and canon) use them; the purity test passes on every module the pool
  analyzes (cycle members and graph-decided modules aside), comparing diagnostics and types, and
  is shown to fail on a planted dependence; the listing and exit policy is a driver function; one per-module record
  keeps one record per module; the field-rank coverage assertion; the two pools share one
  queue and stop guard, the injection
  points sit in the shared bookkeeping, and each never-hang test is shown to hang without its
  guard (committed as re-plants).
- **Status:** done (milestone-E2).

### E3 — Vocabulary
- **Goal.** `nuni_base` and `nuni_ir` say what they are.
- **Acceptance.** One strongly-connected-components function in `nuni_base`, used by canon and the
  driver; `rng` leaves `nuni_base` unless the seeded I12 mode needs it there (the E3 plan
  decides, keeping the mutant manifest matched); `nuni_ir`'s `lib.rs` split by domain; spans as
  named types; every depth cut in `nuni_ir` records a `Limit` through its caller (if a snapshot
  input reaches one, that `Limit` is a stated change, re-recorded in a commit of its own; the
  same rule holds in E6 and E7).
- **Status:** done (milestone-E3).

### E4 — Syntax
- **Goal.** The CST has one declared shape; `nuni_syntax` reads like its grammar.
- **Acceptance.** E4 declares the CST as built: no kind, slot or nesting changes (reshaping
  waits for the formatter, as a stated change). The shape table, accessors and generic walk
  (Interfaces, D22), with the whole-tree consumers (`mutate`, matching the mutant manifest;
  `dump cst`; the snapshot recorder; the harness; the syntax tests) moved onto the walk; shape conformance (Verification); syntax's `messages`
  module; the lexer and parser reworked line by line; one set of scans (D4: the scalar ones;
  `simd.rs`, the `Scan` generic, `lex_scalar`, I4 and its fuzz target removed, and the source
  padding too unless the lexer still relies on it).
- **Status:** planned.

### E5 — Canonicalization
- **Goal.** Canonicalization reads accessors and says what it does.
- **Acceptance.** No `children()`, raw token scan or `SyntaxKind` dispatch on a node's interior in
  canon, the driver or the fuzz target, and `SyntaxTree::children` crate-private; canon's
  `messages` module; every line reworked.
- **Status:** planned.

### E6 — Types
- **Goal.** Inference, exhaustiveness and the `main` checks read like their algorithms.
- **Acceptance.** Inference's variables, levels and scratch state as vocabulary types; every depth
  cut in `nuni_types` records a `Limit`; `nuni_types::messages`
  (D23); every line reworked, each module
  opening with its algorithm and citations.
- **Status:** planned.

### E7 — Recheck, driver, CLI
- **Goal.** The trusted checker, the driver and the binary are as small as they can be.
- **Acceptance.** Recheck reports an error, never "equal", where its depth runs out; an allowlist
  test of the
  `nuni_ir` items it uses, presented as the small trusted checker; the graph's `Note`
  diagnostics (Interfaces, the one stated output change, re-recorded; the CLI prints them as
  `note`, and `projected_verdict` skips them) with a check that every
  non-`Accept` verdict but a shadowed module has one; a test pinning the limit order (parser 512
  < builder 1,000 < inference 10,000); every line of the driver reworked; the CLI's arguments parsed by `clap` (derive), the
  one external crate the `nuni` binary takes (`docs/after-parity.md`, the toolchain CLI; the
  frontend crates stay dependency-free, D10), its usage and error texts a stated output
  change.
- **Status:** planned.

### E8 — Suite, harness, tools; close
- **Goal.** The gate code, tests and tools are reworked last, and the phase is recorded.
- **Acceptance.** `nuni_suite`, `nuni_parity`, the fuzz targets, perf scripts and tests reworked in
  a step of their own, after which the planted changes are re-run; the crate-graph test moves to
  `nuni_suite`; the Unicode table generator leaves the harness; the gate projects re-measured;
  the plan matches the code; fresh `simplicity-auditor` and `architecture-auditor` passes clean;
  tagged `elegance`.
- **Status:** planned.

### M7 — The self-sufficient suite (after E8; `docs/architecture-review.md` D-3; owner confirmed 2026-11-30)
- **Goal.** nuni's own suite catches, with no oracle, what the oracle caught, so the harness
  can be retired after the formatter.
- **Acceptance.**
  - The layer-4 gates pass (re-plants; mutant kill sets; performance baselines recorded).
  - Alias-preserving types are reported against the oracle's (the brief's metric, not gated).
  - The frozen suite and the oracle-free checks pass built without `nuni_parity` and
    `nuni_elm_project`, with no elm binary and no `ELM_HOME`, on the vendored prelude.
  - M7's close is tagged `frontend-parity`. The plan that deletes the harness, after the
    formatter, re-runs the gates and tags the last commit that has it `elm-parity`.
- **Status:** planned.

## Review history
Kept in `docs/review-log.md` ("Architecture plan").
- Closing check (DRY-RUN): 2 blockers fixed (type entries bounded, with a digest per type and a
  size measurement in E1; E4 declares the CST as built); internals in E-acceptance cut back to
  intent; the fuzz corpora named and run through `check`, the listing policy recorded, the purity
  test's scope, `projected_verdict` and the limit-cut rule stated.
- Elegance review, round 2: the 4 critics confirmed the round-1 fixes and raised 5 problems the fixes introduced, all fixed: the recorder rule (format or behaviour, never both; the baseline is E1's first recorder commit, its output stored); the fuzz corpora frozen at E1; the field rank owned by the session, extended after every merge, asserted from E2; `children` made private in E5, after its consumers move; the planted changes committed. Cut: the delegations to a pointer.
- Elegance phase (2026-11-29): `docs/architecture-review.md` (verdict NEEDS WORK) became E1–E8,
  D21–D23; drift corrected (syntax signatures, the interface's shape, the field rank, D16); M4–M6
  cut to one line each; M7 moved after E8.
- Elegance review, round 1 (ARCHITECT, DRY-RUN, VERIFIER, FAILURE-MODES): 18 blockers, 7 distinct, all fixed: the mutant manifest; the `Note` kind for graph diagnostics (shadowed modules exempt); a public generic walk beside the accessors; the job builders and fresh-closure purity; `nuni_ir`'s allowed algorithms and the renderer's home; the snapshot's manifest, re-record rule, inputs (fuzz corpora, limits), both retention modes and planted classes; scaling and RSS gated. Milestones reordered per crate, bottom-up (E1–E8). Cut: Check R's digest detail, the settled delegations and risks, D24–D25 into Risks.
- E1 CP5: E1's acceptance names four black-box re-plants, not six: two bugs (M4-CP3-R1-B3,
  M5-CP2-R1-N4) show in no output, so their tests stay on internal interfaces.
- 2026-11-29 (owner): `clap` moves into E7, where the CLI is reworked, instead of waiting for
  the toolchain commands.
- 2026-11-29 (owner): one set of lexer scans survives. D4 superseded on its own measurement
  (SIMD saves 3%); E4 removes the SIMD scans and I4.
- 2026-11-29 (owner): elegance closes fuzz at the long budget only the targets over changed
  code; the others run 10 minutes.
- blueprint final
