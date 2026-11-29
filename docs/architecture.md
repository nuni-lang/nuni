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

## Current state
M1–M3 are done (tags `milestone-1`…`3`); M4 is at its close; `docs/status.md` says where work is.

Facts verified in elm/compiler 0.19.1 that the design relies on are listed in the M1 plan
("Facts verified").

## Components
A Cargo workspace. A crate exists only where its boundary enforces something.

| Crate | Responsibility | Must not |
|---|---|---|
| `nuni_base` | Byte spans, IDs, symbol interner, diagnostics, a fast hasher, index vectors | know any syntax |
| `nuni_syntax` | lexer, lossless CST, recovering parser, printer, typed AST views | resolve names or see other modules. Its only dependency is `nuni_base`, so the future formatter carries no semantics |
| `nuni_ir` | data definitions: HIR, type table, schemes, typed IR, `Interface` | hold algorithms beyond construction and traversal. It is the contract for sema, recheck and the backend |
| `nuni_canon` (from M5) | default imports, canonicalization (syntax to HIR), the Names rules | do IO, or see other modules except through `Interface` |
| `nuni_types` (from M5) | inference, exhaustiveness, the `main` checks (`elm_compat`), interface extraction, over HIR | depend on `nuni_syntax` (inference sees no syntax; owner, enforced by the crate graph), do IO |
| `nuni_recheck` | independently verifies a typed IR | depend on `nuni_canon` or `nuni_types` (enforced by the crate graph) |
| `nuni_driver` | import graph, parallel scheduling, results; a pure function from in-memory `Project` to results | touch filesystem, network or `elm.json` |
| `nuni_elm_project` (scaffolding, std-only) | reads `elm.json`, `$ELM_HOME` (default `~/.elm`) and source dirs, and builds a `Project` | be a dependency of any frontend crate |
| `nuni` (bin) | `dump`, `check` | contain semantics |
| `nuni_suite` (lib, `publish = false`, std-only; from M4) | what outlives the harness: the test-header format and its writer (`freeze`, `bless`), the nuni-against-header runner, the normalized-type printer, parser and comparator, type and digest extraction, the oracle-free checks' drivers, the bank's generators, and a test-project loader (Conformance tests, "Loader") | use `nuni_elm_project`, dependency solving or `ELM_HOME`; `nuni_parity` may depend on it, never the reverse |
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
  module ID, file, canonical name, interner, the same imports, the session's field rank (field
  symbols ordered by string, computed once after the phase-2 merge) and `through`.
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
  - The rules both sides follow are settled in the M3 plan (Check R, "Rules both sides follow").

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
| D1 | Crates as in Components | single crate; one crate per pass | The boundaries enforce five things: syntax is free of semantics, inference is free of syntax (M5, owner: `nuni_canon` / `nuni_types` replace `nuni_sema`), recheck is independent, the harness is never linked, and the driver does no IO. Fewer crates keep build times down (Roc's lesson). | OPEN |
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
| D20 | A self-sufficient suite in `nuni_suite`: oracle-free checks, frozen headers, a bank, regressions, re-plant and mutant gates; elm/core and elm/json vendored as fixtures; `bless` with a reason | keep the harness; an exhaustive rule-per-clause suite; a corpus snapshot; a nuni stand-in core; fetching the prelude | Owner: no oracle and no exhaustive suite after parity. Layers, prelude, `bless`, the freeze step at every close and the gates are LOCKED; formats and bank size OPEN until M7, LOCKED after. | LOCKED (owner) |

## Delegated decisions
M1–M3's, all settled, are in their milestone plans.
| Decision | Milestone | Constraints |
|---|---|---|
| `elm_compat` rule list (kernel imports, `main`) | M3, M5 | each rule has a `DiagCode`. The port and effect rules are Syntax rules owned by the parser since M2 (`ParseOptions`) |
| Union-find encoding and layout | M4 | flat arrays, no per-variable allocation, I5 |
| Pattern-matrix representation | M5 | Maranget |
| CLI dump formats | M2–M4 | documented in `--help`, plus `--json` |

## Risks & mitigations
Settled risks (verdict method, `.elmi` decoding, corpus yield) are recorded in the M1 and M2 plans.
| Risk | Mitigation or decision rule |
|---|---|
| `.elmo` `Opt.Expr` differs systematically from a source-level reading: generated port encoders and decoders, `VarEnum`/`VarBox` constructors, effect managers. | The M3 plan starts by decoding elm-spa-example plus one port module and diffing them by hand against a canonical reading. Each systematic difference becomes a `normalize` rule before Check R gates anything. |
| 10x is missed. | M2 profiles the oracle; M3 and M4 track nuni. If M4's ratio is under 10x and less than 2x headroom remains, the M6 plan starts with: interface instantiation, allocation in inference, then scheduling (amended by the M6 plan on its spike: scheduling and the serial stages first). The gate stays. |
| Type normalization disagrees legitimately. | Aliases are expanded and variables renumbered; any remaining known difference becomes a `normalize` ledger rule with a test. |
| The spec lags behind the code. | A rule is done only with tests; `spec-coverage` runs at every milestone close, and each milestone's acceptance includes its chapters. |
| A nightly regression. | The toolchain is pinned; bumping it is a commit that runs the full gate. |
| elm/core quirks (`effect module`, `Elm.Kernel.*`, `infix right 5 (::) = cons`). | Isolated in `elm_compat`; M3's acceptance includes elm/core, json, html, browser and virtual-dom. |
| The frozen suite misses what the corpus caught. | The M7 mutant gate (Verification, layer 4); a regression reduced from corpus code is rewritten so no third-party code remains. |
| `~/.elm` lacks packages, such as elm/browser. | `nuni_elm_project` honors `ELM_HOME`. Tests point it at the harness's pre-filled `ELM_HOME`. |

## Milestones
Brief scenarios: S1 inspect, S2 prove parity, S3 check a project, S4 benchmark, S5 survive
garbage, S6 look up a rule.

### M1–M3 (done)
- M1 — Vertical slice and the oracle: one module through every stage, compared against the oracle. Done (milestone-1).
- M2 — Lossless syntax at speed: the full 0.19.1 syntax except GLSL, lossless and recovering, at target speed; the corpus. Done (milestone-2).
- M3 — Modules, imports, names, parallel driver: projects load and canonicalize in parallel; import and name errors and Check R match the oracle. Done (milestone-3).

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
  - `nuni_suite` exists with the nuni-against-header runner (a planted wrong header fails it);
    `freeze` has frozen every conformance test; re-plant patches exist for M4's frontend bugs,
    each paired with the existing test it fails.
- **Status:** done (`milestone-4`).

### M5 — Exhaustiveness, `main`, recovery
- **Goal.** All phases checked, and recovery locality.
- **Acceptance.**
  - Gate A is 100% over all phases on the corpus and the full negative suite (S2 clean).
  - I9 holds over all phases.
  - A file with several independent errors, including a syntax error, reports all of them (S3).
  - Error-position metrics are reported.
  - Spec chapters on patterns and evaluation, and the diagnostics appendix, are written.
  - `spec-coverage` passes (S6).
  - Its tests are frozen and its bugs have `regress:` tests and re-plants; the bank exists (its
    first generators: types, names, mutants of its own programs); M1–M4's bugs are backfilled.
  - `nuni_sema` is split before exhaustiveness lands (owner's decision, 2026-11-28):
    canonicalization (syntax to HIR) in one crate, inference and exhaustiveness (HIR to typed
    IR) in another that does not depend on `nuni_syntax`, enforced by the crate-graph test. The
    M5 plan settles the names and whether `analyze` stays one entry point for the driver.
    Inside the inference crate, constraint generation, solving and unification are separate
    modules (as in Elm's `Type.*` and Roc's crates); the solver becomes its own crate only
    when a test needs it apart from the HIR.
- **Status:** done (`milestone-5`).

### M6 — Speed and memory gates
- **Goal.** Meet the performance bars.
- **Acceptance.**
  - `nuni_parity bench` (S4) shows at least 10x the fastest release on every gate project, with peak RSS below it.
  - Adversarial workloads stay within bounds.
  - Every earlier gate still passes.
  - Its tests are frozen and its bugs have `regress:` tests and re-plants.
- **Owner's decision (2026-11-29):** the milestone closes at noredink-ui 8.7x, elm-pages 8.2x and
  mega 18.1x against the fastest release, with peak RSS 15–40x below it everywhere; the 10x bar
  is not met on two gate projects and is not pursued further now. The remaining levers (overlap
  analysis with parsing; the chain-bound modules) are in `docs/after-parity.md`.
- **Status:** done (`milestone-6`).

### M7 — The self-sufficient suite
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
- M5 CP1: `nuni_sema` split into `nuni_canon` and `nuni_types` (owner's decision; Components,
  Interfaces, D1); type construction and the payload rule moved to `nuni_ir`.
- M5 cleanup (OPEN, M5-D1): `nuni_types::check` takes canonicalization's diagnostics. The
  split had left three callers (the driver, the fuzz target, the test helper) each deciding
  the no-`Limit` rule and merging the two lists; `TypesInput::canon_errors` is gone.
- M6 plan (OPEN, M6-D4): the speed bar is timed against 0.19.1, 0.19.2 and 0.19.3 (brief); the spike found 0.19.3 fastest and nuni at 4.9x, with about 40 of 60 ms in loading, parse waves and end-of-run work, so the risk rule's order (instantiation, allocation, then scheduling) is changed to scheduling and the serial stages first.
- blueprint final
