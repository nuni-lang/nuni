# Language ideas

Ideas for where nuni may go once it diverges from Elm 0.19.1: what would make it a pleasant,
fast language for backend programs. **These are ideas, not decisions.** Nothing here is
planned or binding; each would go through `/write-plan` (and the user) before it is built.
Elm's implementation accidents are tracked separately in `docs/elm-legacy-decisions.md`.

The two largest departures from Elm, in syntax and behaviour, are the `task` notation and
abilities. Everything else is smaller.

## What to keep
Purity, no runtime exceptions, one way to do each thing, a small syntax, and error messages
as good as Elm's. A reader should know what any program does from its text.

Deliberately not wanted: general typeclasses or higher-kinded types, macros, exceptions,
mutable variables, null.

## 1. Effects: `Task` is the only effect type
The browser's `Cmd` and `Sub` go; a server handler is `Request -> Task Error Response`.
Long-running work (workers, timers, queues) is platform-provided functions that take or
return tasks. The platform (the host) decides which effects exist; the language stays pure
(as in Roc's platforms), and FFI to C libraries happens there, not in user code.

**`task` blocks** are sugar that desugars exactly to `Task.andThen`; they add no second
mechanism:

```elm
handle req =
    task
        user <- Db.getUser req.userId
        orders <- Db.orders user.id
        Task.succeed (render user orders)
```

**Concurrency is structured and explicit**, three combinators over the same type; if one
child fails, the others are cancelled, and no task outlives its parent:

```elm
Task.both : Task e a -> Task e b -> Task e ( a, b )
Task.all : List (Task e a) -> Task e (List a)
Task.race : List (Task e a) -> Task e a
```

`Task.map2` stays sequential, as in Elm: ported code keeps its meaning, and concurrency is
only ever visible in these three names.

Considered and set aside: algebraic effects with effect rows (Koka): expressive, but a large
type-system addition and two kinds of functions; purity inference with direct-style
effectful calls (Roc's current direction): effects stop being values, and concurrency is
its weak spot.

Costs to accept: effectful helpers are "coloured" (they return a `Task`); each `andThen` is
a closure, which the backend must inline or fuse; combining error types needs `mapError`
into a shared union (extensible unions could address that later, separately).

## 2. Abilities: a closed set of constrained polymorphism
Elm's `comparable`, `number` and `appendable` are typeclasses only the compiler may define,
which is why `Dict` keys are limited and every library writes encoders by hand. Abilities
(after Roc's) replace them.

**The set is closed: abilities are defined only in core.** Users implement them but do not
create new ones, so generic code has one style: abilities for these universal behaviours,
explicit functions (as in Elm today) for everything else. The set can open later; starting
closed is the reversible choice.

| Ability | Replaces or enables |
|---|---|
| `Eq` | `==`; comparing functions becomes a compile error instead of Elm's runtime crash |
| `Ord` | `comparable`; `Dict` and `Set` keys of any orderable type |
| `Hash` | hash maps |
| `Num` | `number`; `Int` and `Float` |
| `Append` | `appendable`; `++` |
| `Inspect` | `Debug.toString`, real and typed |
| `Encode`, `Decode` | hand-written codecs (section 3) |

**Constraints** trail the annotation, so the type reads first:

```elm
sortBy : (a -> k) -> List a -> List a
    where k : Ord
```

**Opting in.** Structural types (records, tuples, lists) implement an ability whenever their
parts do. A named custom type opts in, because an opaque type has invariants a derived `Eq`
or `Decode` could break:

```elm
type Version
    = Version Int Int Int
    implements (Eq, Ord, Hash, Inspect)
```

Derived behaviour is fixed: `Ord` by constructor order, then fields left to right; records
get no `Ord` (field order is not meaningful).

**Custom implementations** live in the module of the type or of the ability (no orphans):

```elm
implement Eq Email
    equals (Email a) (Email b) =
        String.toLower a == String.toLower b
```

## 3. Encoding and decoding: one data model, formats as libraries
`Encode` and `Decode` target one fixed data model; each format is an ordinary library
converting between it and bytes, so the ability set stays closed:

```elm
type Data
    = Null
    | Bool Bool
    | Int Int
    | Float Float
    | String String
    | Bytes Bytes
    | List (List Data)
    | Record (List ( String, Data ))
    | Variant String (List Data)

ability Encode a
    encode : a -> Data

ability Decode a
    decode : Data -> Result Decode.Error a    -- errors carry a path: user.orders[2].id
```

Formats expose the same shape: `Json.encode`, `Json.decode`, `MsgPack.encode`,
`Toml.decode`, … over the same derived implementations. Their differences stay in the
libraries: MessagePack has real bytes and sized integers, and records as maps or (an
option) positional arrays; TOML has no null (`Nothing` is omitted) and needs a table at the
top, so `Toml.encode` returns a `Result`; YAML resolves anchors into plain `Data` and
rejects custom tags. A shape the derivation does not fit (a renamed field, an ID encoded as
a string) is a hand-written `implement`, not serde-style attributes.

The semantics is the tree; the backend may fuse it away (a known format's serializer
inlined into the encoder), the same fusion `Task` chains need. The alternative, serde's
visitor style, is faster without fusion but makes every format a record of about fifteen
callbacks.

## 4. Performance without new syntax: in-place updates
The native backend is planned with reference counting. With reuse analysis in the style of
Perceus (Koka, Roc), an update to a value nobody else holds mutates it in place:
`Array.set`, `Dict.insert` and record updates become amortized O(1) with no change to the
language. The typed IR the frontend produces is what the analysis needs.

Fast pure code also needs: self tail calls as loops (Elm already does this), unboxed scalars
through monomorphization, and direct, hoisted bounds checks on `Bytes` access. With those, a
scalar parser should land within roughly 2–5× of hand-written C (Koka and Roc are the
evidence).

The goal is code compiled as efficiently as possible, so one possibility is to treat records
as plain structs (flat, unboxed values) whenever possible, avoiding allocation, indirection
and reference counting. Records are immutable, so the representation never changes a
program's meaning. Recursive types need a box, large or widely shared records may be cheaper
boxed, and fixed field offsets for extensible records depend on monomorphization.

## 5. `Simd`: portable vectors as plain values
To write fast parsers in nuni instead of the runtime, a small module of fixed-width vector
types and pure lane-wise operations (the model is Rust's `std::simd` and Zig's `@Vector`,
not CPU intrinsics):

```elm
load : Int -> Bytes -> Bytes16          -- bytes past the end read as 0: total, no crash
splat : Int -> Bytes16
eq : Bytes16 -> Bytes16 -> Mask16
or : Mask16 -> Mask16 -> Mask16
lookup : Bytes16 -> Bytes16 -> Bytes16  -- per-lane table lookup, for byte classification
bits : Mask16 -> Int                    -- one bit per lane; then Bits.trailingZeros, popCount
```

```elm
nextSpecial : Int -> Bytes -> Int
nextSpecial i bytes =
    if i >= Bytes.width bytes then
        i
    else
        let
            chunk = Simd.load i bytes
            hits = Simd.bits (Simd.or (Simd.eq chunk quote) (Simd.eq chunk backslash))
        in
        if hits == 0 then
            nextSpecial (i + 16) bytes

        else
            i + Bits.trailingZeros hits
```

Pure, total and deterministic on every CPU: the compiler lowers it to SSE, NEON, or plain
scalar code, and the scalar lowering doubles as a reference to diff any program against
(the lexer's SIMD/scalar twin, made automatic). Limits: 128-bit first (`Bytes16`), since
Cranelift's wider-vector support is limited; it needs a 64-bit `Int`, byte-level `Bytes`,
and unboxed vectors. It is a lower level of code, as `Bytes` is below `String`: most code
never uses it; parsers and codecs do.

**What stays native:** with `Simd`, scanning, classification, UTF-8 validation and a
simdjson-style structural index are nuni code. Only float parsing and shortest printing
(Eisel-Lemire, Ryu), which are about exact arithmetic, stay runtime primitives. Every format
grammar stays in nuni: runtime code is unsafe and outside the type system, and keeping
formats as libraries lets anyone add one. A function moves native only when a profile
shows nuni is the bottleneck and the function is small, format-agnostic and exactly
specified.

## 6. SQL: typed queries from SQL files
In the style of Go's sqlc: real SQL in `.sql` files, checked against the actual database by a
generator that writes typed nuni modules. No query-builder DSL, no macros, no strings built
at runtime.

```sql
-- queries/Users.sql

-- name: userById :one
SELECT id, email, display_name, created_at FROM users WHERE id = $1;

-- name: createUser :one
INSERT INTO users (email, display_name) VALUES ($1, $2) RETURNING id;
```

`nuni sql` asks the database what each query means (Postgres's `PREPARE` reports parameter
and column types), against a development database built from `migrations/*.sql`. The output
is committed, so ordinary builds need no database; CI regenerates it and fails on a
difference.

```elm
-- Generated from queries/Users.sql. Do not edit.
type alias UserByIdRow =
    { id : UserId, email : String, displayName : Maybe String, createdAt : Time.Posix }

userById : Db.Conn -> UserId -> Task Db.Error (Maybe UserByIdRow)
createUser : Db.Conn -> { email : String, displayName : Maybe String } -> Task Db.Error UserId
```

- `:one` gives a `Maybe`, `:many` a `List`, `:exec` nothing; a nullable column is a `Maybe`.
- Several parameters are a record, so `$1` and `$2` cannot be swapped.
- Rows decode through the `Data` model (a row is a `Data.Record`): a column mapped to a type
  of your own (`users.id` to `UserId`) uses that type's `Encode`/`Decode`. No
  database-specific mapping mechanism.
- Transactions are structured, like concurrency: `Db.transaction pool (\conn -> task …)`
  commits when the task succeeds and rolls back when it fails or is cancelled.

Weak spots: dynamic queries (most fit nullable parameters and arrays, `($1::text IS NULL OR
email = $1)`, `id = ANY($2)`; a small typed builder library could come later, as a library);
generation needs a running database at development time; production schema drift (a
generated `Db.verify` could compare a schema fingerprint at startup). Chosen over a builder
DSL (esqueleto, diesel) because a DSL must re-model every SQL feature (window functions,
CTEs, `ON CONFLICT`), so users learn two languages; here the query language is SQL and the
types come from the database itself.

## 7. Smaller things
- Field punning in record construction: `{ name, age }`.
- Record update on any expression, not only a variable: `{ model.user | name = n }`.
- Pattern guards in `case`: `n if n > 0 ->`.
- String interpolation, and multiline strings without the `"""` quirks.
- A real 64-bit `Int` with defined overflow, separate from `Float`; `Char` and `String` as
  Unicode scalar values, not UTF-16.
- No arbitrary three-element limit on tuples.

## AI pipelines
Programs whose difficulty is "a model returns something messy, and every failure must be
handled and costed" (an editorial pipeline of fetch, screen, triage and edit stages over a
Postgres queue, for example) are a strong fit: their hard parts are boundaries, which is where
nuni's types, effects as values and typed SQL are strong; speed matters little (they wait on
models and the network). What such a TypeScript codebase writes by hand becomes types:
- **Outcomes as a type,** not exceptions in three shapes: `Task AiError a` with
  `Declined Usage | Unusable String Usage | Provider Http.Error | Limit Usage`; every caller
  handles every case, and no billed call loses its usage.
- **The type is the schema:** a custom type such as `Category` is the structured-output
  schema, the decoder, and the exhaustive `case` at once; nothing to keep in sync.
- **Replay and evals:** model calls recorded and replayed at the `Task` level make stage
  runs reproducible.
- **Fallbacks and fan-out** (a cheaper tier, then the standard one; a second reader) are
  `race` and `both`.

**`nuni-lang/ai`**, an official package of primitives, not a framework:

```elm
generate : Model -> Request -> Task AiError (Response a)
    where a : Decode               -- the JSON Schema sent to the model is derived from `a`

type alias Response a =
    { value : a, usage : Usage, model : ModelId }
```

Tools are `Ai.tool name description run`, whose argument type gives the input schema (the
decoder captured in a closure stands in for existential types); the agent loop is one
function, `Ai.agent : Model -> List Tool -> Request -> Task AiError (Response a)`; retries,
fallbacks, budgets and timeouts are visible `Task` functions, never hidden flags; `Ai.fake`
scripts responses for tests; usage is in tokens, and prices stay in configuration. Providers
are separate packages (`nuni-lang/ai-anthropic`, `ai-openai`, …), so vendors' API churn never
versions the core; MCP is `nuni-lang/mcp`.

Prerequisites, all language or core work, which the package then tests: JSON Schema derived
from `Decode` types; a `Stream` type in the `Task` world for token streaming (Elm has none;
it must stay the one way to stream); compile-time file embedding, so prompts kept as Markdown
are part of the build, ideally with typed placeholders.

## Editor tooling
Three pieces, each for a different job, built at the start of divergence (until then the
syntax is Elm's and existing Elm grammars serve):

| Piece | Gives | Used by |
|---|---|---|
| Language server, inside the `nuni` binary (`nuni lsp`, as Gleam does) | hover types, definitions, diagnostics, rename, completion, semantic highlighting | VS Code, Neovim, Helix, Zed, Emacs, Sublime; JetBrains through LSP4IJ |
| tree-sitter grammar (`nuni-lang/tree-sitter-nuni`) | instant highlighting, folding, structural selection, indentation, without a server | Neovim, Helix, Zed, Emacs 29+, GitHub code navigation |
| TextMate grammar | highlighting where tree-sitter is not used | VS Code's base layer, Shiki (doc sites), GitHub through Linguist |

The grammars are kept honest the way everything else is: our parser is their oracle. The
tree-sitter grammar must parse every test and corpus module with no error nodes and with the
same top-level structure and spans as our CST (layout needs an external scanner, exactly
where a grammar drifts); the TextMate grammar must cover the same byte ranges as our lexer's
keywords, strings, comments, numbers and operators. Every syntax change then updates the
parser, the formatter and both grammars together, and the tests fail until they agree.

Also borrowed: one binary for everything (`build`, `check`, `format`, `test`, `lsp`, `docs`,
`add`), compiler-generated structured docs rendered by one site, editor support maintained
by the language team, and the Debug Adapter Protocol once there is a native backend.

## Order: compiler parity, then formatter parity, then divergence
After compiler parity (around milestone 6), the formatter is written the way the compiler
was: our own design, checked against the reference, here elm-format 0.8.x, until its output
is identical. Only then do the language and the formatter diverge, together, so every new
construct ships with its canonical layout. (The language server is not ported first: it is a
front end on compiler queries with no oracle output, built natively after divergence starts.)

- **Oracle:** byte-identical output on every corpus module, plus invariants: formatting twice
  changes nothing, the program's canonical tree is unchanged, no comment is lost.
- **Deliberate fixes:** a formatter ledger like `parity/ledger.toml`. Upstream bugs we fix are
  named entries with their own tests; the user's earlier Rust port of elm-format found a
  number of unfixed upstream bugs, which seed it.
- **Scope:** format valid 0.19 code as elm-format 0.8.x does; nothing else (no 0.17/0.18
  upgrades, no `--elm-version` modes, no JSON AST export).
- **Keep the corpus until formatter parity:** it is the formatter's oracle data too. It (and
  everything Elm-specific) is deleted after that; no Elm packages are carried over.

## Backend: decisions
Owner decisions (2026-12-04, also in the brief): Cranelift is the code generator, libc is
allowed, Linux x86-64 comes first and nuni is multiplatform later. TLS, crypto, compression
and DNS come from existing libraries (rustls or OpenSSL, zlib, zstd) through platform
effects. nuni's own middle end does the optimizing and hands Cranelift the most efficient
IR it can. That is necessary, not optional: Cranelift "doesn't currently perform mid-level
optimizations" (`cranelift/docs/compare-llvm.md`), has no auto-vectorizer, and published
runtime comparisons put it from about 10% to over 2x behind LLVM (Wasmtime/V8 readings on
the Bytecode Alliance Zulip; Wasmer's 2021 benchmarks); no primary source gives a firmer
number. Its value is compile speed, a JIT (`cranelift-jit`, for a REPL and test runner),
and x86-64, AArch64 (both with full SIMD), RISC-V and s390x object code.

The rest was decided by Claude on the owner's instruction ("pick whatever's fastest"),
after research with sources (2026-12-04). Each choice is OPEN to measurement when the
backend is planned.

**No polymorphic recursion, no non-regular types** (owner, 2026-12-04). After parity, every
use of a definition inside its own recursive group is at that definition's own type
parameters (direct or through another member), and a type's recursive occurrences take its
own parameters unchanged (`type Nested a = Nest (Nested (List a))` is rejected). Why: (1)
Hindley-Milner inference stays complete, so no program needs an annotation to type-check
(inference with polymorphic recursion reduces to semi-unification, which is undecidable:
Henglein, TOPLAS 1993; Kfoury, Tiuryn and Urzyczyn 1993); (2) every program monomorphizes
completely, so every value has a static layout and nothing is boxed for lack of a type; (3)
it replaces Elm's inconsistent half-rule (`elm-legacy-decisions.md`) with a uniform one.
Precedent: Standard ML has none; Rust stops with "reached the recursion limit while
instantiating". Lost: nested data types, whose use is encoding invariants in types.

**Monomorphization by layout.** One copy per layout, as Go's GC-shape stenciling does
(`proposal/design/generics-implementation-gcshape.md`). The layout key includes which
words are pointers, since reference-count code depends on it; equality, comparison and
hashing differ by type even when layouts match, so they get a copy per type. Finite is not
small (`f` at `(a, a)` doubles per level), so the middle end has an instance budget per
definition and reports a limit past it, like the frontend's other limits.

**Memory: Perceus reference counting**, no cycle collector. Immutable inductive data is
never cyclic (Perceus, PLDI 2021, section 2.7.4; Koka ships none); the two remaining
sources are closed off: local recursive functions are lambda-lifted so no closure holds
itself, and recursive values (`xs = 1 :: xs`) are rejected, as Elm already does. Order of
importance, from Lean's ablations ("Counting Immutable Beans", IFL 2019, Fig. 6): reuse
(off: geomean about 1.4x slower, up to 3.2x), then non-atomic counts (all-atomic: 1.13x to
2.31x slower; Perceus reports 5% to 59%), then borrowed parameters (about 2% overall, up to
16% on some). Values are marked shared when they cross threads, and only those use atomic
counts (Lean's single-/multi-threaded tags). Allocator: mimalloc-style per-thread sharded
free lists (Leijen, Zorn, de Moura, MSR-TR-2019-18), which Koka and Lean use.

**Closures: lambda sets with an erased fallback.** Every function type carries its lambda
set. Where the set is finite and known, a closure is a tagged value with its captures as an
inline payload and a call is a switch (a direct call when the set has one member), so
captures are ordinary values that inlining, unboxing and reuse all see. Elsewhere (recursive
lambda sets, a set past the instance budget, a value crossing a foreign boundary) it is an
erased closure: one allocation holding a code pointer, drop glue, the count and the
captures. Evidence: lambda set specialization gave up to 6.85x under MLton and 3.45x under
OCaml (Brandon et al., PLDI 2023); Roc ships this hybrid. Risk, also from Roc's tracker:
compile time and code size (#13560 solver time about n^4 on deep currying, #13627 build 10 s
to 129 s, #13686 non-termination), and recursive lambda sets. Hence the budget, an explicit
fallback rule, and compile-time workloads for deep currying and many call sites.

**`Int`: 64-bit, overflow traps in every build.** `+`, `-` and `*` jump to one shared cold
abort on overflow (Cranelift's overflow-flag instructions and `trapnz`; the shape clang emits
as `add; jo; ud2`), and the middle end removes checks it proves unnecessary. Explicit
operations cover the other cases: wrapping (hashing, PRNGs, checksums) and checked ones
returning `Maybe`. No bigint by default (a tag test per operation, and `Int` would stop
being a plain scalar); an arbitrary-precision type can be a library. Why not wrapping,
which is strictly fastest: trap-only checks measured 1.01x on bzip2 (Dan Luu, "Integer
overflow checking cost") and about 10% of the cost of Rust's checks on algorithm
benchmarks (Zhang et al., "Towards Understanding the Runtime Performance of Rust"), while
35% of studied packages overflowed in their own tests (Dietz, Li, Regehr, Adve, TOSEM
2015); and one behavior in every build, unlike Rust's debug/release split (RFC 560). Roc
made the same choice. Decision rule: the backend plan measures the perf workloads with
checks on and off after check elimination; past 5% geomean, revisit.

**`Task`: stackless state machines, thread-per-core.** After monomorphization, `Task`
chains compile to state machines holding only the live values at each suspension, with
slots reused across states, and `andThen`/`map` chains fuse into one frame per request.
Pure code never suspends, so it stays on the native stack; `Task` is the only colour. One
worker per core, each with its own `io_uring` ring (glommio and monoio on Linux), tasks
pinned so their counts stay non-atomic; moving a value to another core is explicit and
marks it shared. Cancellation drops the frame (generated drop glue per state) and cancels
the pending operation. Evidence is per mechanism, not a head-to-head: stackful designs pay
per-task stacks (BEAM spawns at 338 words, Erlang memory docs), and Rust shows nested state
machines bloat without slot reuse (Rust 2026 project goal on async future memory). Risks:
a long CPU-bound handler blocks its core, and per-core rings make load balancing harder.
Decision rule: add work stealing (and atomic counts for stolen tasks) only if measured
imbalance shows it.

**One low IR, two possible emitters.** Cranelift does the back half (instruction selection,
register allocation, encoding, calling conventions, unwind tables, object files, JIT, several
architectures); none of that is optimization, and writing it ourselves would likely not beat
it (its allocator, regalloc2, is the reusable part, and the rest is most of Cranelift's `isa`
code again). What remains open is the low-level part of the gap to LLVM: nobody has measured
Cranelift against LLVM on input a strong middle end already optimized (the published gap, up
to about 2x, mixes in mid-level losses; Cranelift's e-graph mid-end gained about 2%, its
regalloc2 up to 10-20%: cfallin.org). So: the middle end ends in one narrow low IR (layouts
explicit, reference counting inserted), Cranelift is the first emitter and the development
tier, and the backend plan's first measurement emits the same low IR as C for clang -O2 with
`musttail` (as Koka and Lean emit C; Lean's LLVM backend ran a few percent behind its C one)
and compares them on the perf workloads. Decision rule: if C is faster by more than the
measured noise on hot workloads, add it (or LLVM) as the release tier, the two-tier pattern
of Zig, Roc, Rust and GHC; the two emitters then also check each other, as recheck checks
inference. QBE is out (about 63-70% of commercial compilers, no SIMD).

**Numeric types** (Claude, on research; the owner may override). `Int` and `Float` are the
only types with full arithmetic; everything else is for a specific job.
- `Int`: 64-bit, overflow traps (above). Bit patterns (hashes, checksums, `u64` wire fields)
  live in `Int` through wrapping operations, logical and arithmetic shifts, and popcount,
  leading/trailing zeros, rotate and byte swap with defined results at zero (Go's
  `math/bits` model; Cranelift has all of them). No unsigned arithmetic types: the Google
  C++ style guide ("On Unsigned Integers"), the C++ Core Guidelines (ES.100-ES.107: unsigned
  only for bit manipulation) and Swift ("`Int` is preferred, even when the values to be
  stored are known to be nonnegative") agree, and Go's maintainers kept `len` signed for the
  same `len - 1` bugs.
- `Float`: 64-bit IEEE. No implicit fused multiply-add (an explicit `fma`, correctly rounded
  everywhere); `min`/`max` with NaN and signed zero pinned once, as base Wasm SIMD does.
- `Byte`: unsigned 8-bit, a storage and bit type: no `+`; `toInt`, `fromInt : Int -> Maybe
  Byte`, `wrap`, and bitwise operations. Literals are checked against the expected type at
  compile time (`0xFF : Byte` is fine, `256 : Byte` is an error). It is what `Bytes` holds
  and what `Simd` lanes are made of.
- `Decimal`: built in, Roc's representation (a 128-bit integer scaled by 10^18,
  `src/builtins/dec.zig`; Roc's tutorial: "the best default choice for ... currency"), with
  trapping `+ - *` and division and rounding that name their rounding mode. Built in rather
  than a library because it needs a 128-bit representation and literals (`12.50`).
- `BigInt`: a library type backed by runtime primitives; arbitrary precision costs a tag
  check per operation (Koka's `kklib/integer.h`; Lean's small `Int` is only 32-bit), so it
  stays out of `Int`.
- Literals: an integer literal is `Int`, `Float` or `Decimal` (and `Byte` when expected); a
  fractional literal is `Float` or `Decimal`; unconstrained, they default to `Int` and
  `Float`. Elm's `number` class grows to include `Decimal`.
- Not now: other sized integers and `Float32`. Narrower types pay off only in memory density
  and SIMD lanes, never in arithmetic: on current cores 32- and 64-bit add and multiply cost
  the same (Agner Fog's tables: Skylake and Zen 4; only Intel's 64-bit divide is slower).
  Binary formats read and write fixed widths through `Bytes` functions that return `Int`. If
  a workload shows record or array density matters, add storage-only sized types then; no
  language makes "storage only" a formal rule (Ada's packed components come closest), so it
  waits for evidence. `Float32` arrives with `Simd` float lanes if ever needed.

**`Simd` and CPU primitives.** Fixed 128-bit vectors only: the common width of SSE, NEON and
Wasm SIMD128, which every portable design settles on (Rust `std::simd`, Zig `@Vector`, .NET
`Vector128`, Highway); wider is not always faster (simdjson's Loongson 256-bit kernel is 5%
slower than its 128-bit one, `doc/implementation-selection.md`) and AVX-512 downclocks some
Intel parts (.NET 8 intrinsics post). Every operation has one exact result on every CPU:
`lookup` gives 0 for indices of 16 and over, float `min`/`max` pin NaN and signed zero, no
relaxed operations (the Wasm relaxed-SIMD proposal shows what nondeterminism looks like).
Masks offer `firstSet`, `count`, `any` and `all` beside `bits`, because AArch64 has no
movemask and the cheap `shrn` form gives 4 bits per lane (Arm's measurements: 3-15%). The
scalar lowering is the reference every lowering is tested against on x86-64 and AArch64.
The CPU level is chosen at compile time, never in the language: x86-64-v2 by default (POPCNT,
SSE4.2, SSSE3 `pshufb`), raisable to v3; ARMv8-A with NEON. Runtime dispatch can come later
since results are identical either way. CRC32C, AES rounds and carry-less multiply are pure
functions with one definition; Cranelift has no opcodes for them (checked: none in
`cranelift/codegen/meta/src/shared/instructions.rs`), so they start as runtime primitives
using the hardware, and become Cranelift opcodes upstream only if a profile shows the call
matters. Float parsing and shortest printing stay runtime primitives.

**Calling C.** Roc's platform model: nuni code never calls C; the platform's host, written
in Rust, wraps C libraries and offers them as pure functions and `Task`s, so purity and
memory safety hold by construction. The host boundary uses the C calling convention
(System V on Linux) with no runtime transition, unlike Go's cgo at about 50-60 ns per call
(golang/go#42469) or GHC's `safe` calls; nuni-to-nuni calls use Cranelift's `Tail`
convention, for guaranteed tail calls (state machines, mutual recursion). Crossing rules,
after Lean 4's FFI (its reference manual): scalars unboxed; buffers lent as pointer and
length for one call, copied or owned by the host if kept; reference-counted values
borrowed by default, owned explicitly; structs by pointer (Cranelift's by-value struct
passing is fragile, and removed on AArch64); no varargs (Cranelift has none,
wasmtime#1030), so the host wraps variadic C; no callbacks from C into nuni (the host turns
events into `Task` completions); C resources are host handles with explicit close and a
finalizer as backstop. Blocking C calls go to a bounded blocking pool and complete back on
the owning core's ring (tokio's `spawn_blocking`, monoio's pluggable pool; Go retakes a
blocked thread's processor after a 20 us sysmon tick, `runtime/proc.go`); sans-I/O libraries
run on the cores themselves (rustls: "doesn't make or accept TCP connections"; c-ares on
socket-state callbacks). Main risk: the host keeps the ownership contract by hand, and a
mismatch is a use-after-free nuni cannot see; so the host's API is declared once in nuni
types and the compiler generates the Rust side of each crossing.

**Platforms.** The language, `Task`, sockets, files and `Simd` are one API with identical
results everywhere; underneath, the runtime has a per-OS I/O backend (`io_uring` on Linux,
`kqueue` on macOS and BSD, IOCP on Windows) behind a completion-based interface (the model
`io_uring` and IOCP share; `kqueue` adapts), and per-CPU `Simd` lowering (SSE/AVX, NEON,
scalar). The test suite proves the semantics per platform; Linux is tuned first.

**Middle-end pipeline** (each stage its own IR, each with an interpreter and a checker, so
stages are diffed against each other the way recheck checks inference): Core (desugared,
explicit types, decision trees, join points for case-of-case without duplication: Maurer,
Downen, Ariola, Peyton Jones, PLDI 2017), monomorphization by layout, lambda sets, functional
optimization (inlining, specialization, known-constructor, case-of-case, unboxing, fusion),
lowering to explicit layouts, Perceus (dup/drop, borrowing, reuse, drop specialization),
then Cranelift.
