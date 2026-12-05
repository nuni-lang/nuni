# Performance log

## guard mode — milestone 1 (no previous tag: whole codebase; no regression gate yet)

### Environment
Ryzen 9 5900X (12 cores, 24 threads), Fedora (kernel 7.3), rustc 1.101.0-nightly
(708c94ef0). Release build with `CARGO_PROFILE_RELEASE_DEBUG=true` and
`RUSTFLAGS="-C force-frame-pointers=yes"`, into `target/perf`. Benchmarks: hyperfine 2.0,
`-N -w 2 -r 15`, median and spread (stdev/median) of `nuni check <dir>`, one thread.
`perf` cannot open any event in this environment (even `task-clock`; `perf_event_paranoid`
is 2 and event opening fails), so CPU profiles use valgrind callgrind (instruction counts)
and allocation profiles use DHAT, on the smaller sizes.

### Workloads (generators in `perf/gen/`, see `perf/README.md`)
- **W1 typical** (`w1-typical-N`, N definitions × 15 lines): annotations, lambdas,
  application, doc and line comments, literals; the M1 subset as real code uses it.
  N = 1,000 / 2,000 / 4,000 / 8,000 (120,000 lines, 1.3 MB).
- **W2 long line** (`w2-longline-N`): one application with N arguments on one line (the
  10 MB-single-line adversarial workload, scaled down); rejected in Types, as intended.
  N = 100k / 200k / 400k / 800k.
- **W3 chain** (`w3-chain-N`): `xN = \_ -> x(N-1)`, the adversarial inference case; ends
  in `Limit` (work budget). N = 2,000 / 4,000 / 8,000 / 16,000.

Noise threshold: spread is 0.8–3.8% run to run, so the threshold is **4%**.

### Baseline (2026-11-23, load 0.7)
| Workload | 1x | 2x | 4x | 8x | Scaling |
|---|---|---|---|---|---|
| W1 typical (ms) | 15.69 | 30.22 | 61.32 | 124.93 | linear (≈ 960k lines/s full check) |
| W2 long line (ms) | 46.23 | 96.38 | 203.34 | 422.26 | linear |
| W3 chain (ms) | 78.17 | 152.61 | 306.18 | 659.03 | linear (budget-bound) |

Profiles (callgrind, instructions): SipHash (`core/hash/sip.rs`, `hash/mod.rs`,
`std/hash/random.rs`) is the top cost on every workload: about 25% of W1, 30% of W2 and
35% of W3. It comes from `std::collections::HashMap` with its default hasher in inference
(local types, instantiation maps, freeze memo, type-table dedup) and canonicalization
(scopes, top-level names). The architecture's D10 intends `nuni_base::hash::FxHashMap`.

### Changes
- hypothesis 1: switch the frontend's `std::HashMap`/`HashSet` (SipHash, about 25–35% of instructions) to `nuni_base::hash::FxHashMap`/`FxHashSet`, as D10 intends. Expected: W1 −15–25%, W2/W3 −20–30%.
- **kept** (`perf: frontend hash maps use FxHash`): `nuni_sema::{infer, canon}` and `nuni_ir::TypeTable` use `nuni_base::hash::FxHashMap`/`FxHashSet`. Medians at 1x/8x: W1 15.69→13.03 / 124.93→103.86 ms (−17%), W2 46.23→36.51 / 422.26→345.60 ms (−18%), W3 78.17→56.01 / 659.03→445.80 ms (−32%), load 0.9. 115 tests pass with the oracle.

### Kept
- FxHash for every frontend hash table (`crates/nuni_sema/src/infer.rs`, `canon.rs`, `crates/nuni_ir/src/lib.rs`): evidence, SipHash at 25–35% of instructions; delta −17% to −32%.

### After FxHash (re-profiled)
W1 by phase (callgrind, inclusive): analyze 72% (inference 38%, canonicalization 32%),
lex 19%. No self frame above 5% on W1, 10% on W2 or 4% on W3; scaling stays linear on all
three. DHAT on W1 2,000: 44.9 MB in 160,728 blocks, peak 18.7 MB; allocator work is about 9%
of instructions.

### Deferred to full pass
- `SyntaxTree::children` allocates a `Vec` per call (36,042 of W1 2,000's 160,728 blocks). An
  inline buffer was measured and rejected (no change); revisit with the CST views' layout in
  M2, for example per-node child ranges.
- `generic_vars` returns a fresh `Vec` per polymorphic use (about 16,000 blocks on W1 2,000).
- The SCC lists are nested `Vec`s (`hir.sccs`), and `tarjan` allocates per definition. A flat
  members-plus-offsets layout would match the HIR's `extra` style.
- (auditor, full pass) `TypeNode::Con(TyCon, Vec<TypeId>)`: nodes are about 32 bytes, with a heap
  `Vec` for every applied constructor. A flat argument array would give 12–16-byte nodes.
- (auditor, full pass) `advance_elm_col` is 5.6% and `lex` 14.7% inclusive on W1; the SIMD lexer
  is planned for M2.
- (auditor, full pass) inference arrays grow by `push`; reserving from the expression and
  pattern counts would avoid reallocation and peak doubling (`Content` was 26.9% of W2's
  peak).
- Add a multi-module workload at M3, when imports arrive.

### Audit (perf-auditor, guard) and follow-up
Noise threshold raised to **6%**: the auditor measured up to 5.8% spread at load 0.5–0.8.
- B1 **kept** (`perf: interfaces publish a frozen table`): the interface cloned the whole module table and its dedup map, against the architecture's "only the types they reference"; the clones and their drops were about 65% of W2's last-level read misses. A first version that walked the schemes into a new interned table regressed W3 by 34% (446→597 ms), because it re-hashed nearly every node. The kept version copies distinct nodes into a frozen table with no dedup map. Results against the FxHash numbers at 8x: W1 103.86→98.64 ms (−5%), W2 345.60→319.26 ms (−8%), W3 445.80→418.28 ms (−6%), load 0.9. 116 tests pass with the oracle.
- B2 **kept** (`perf: inference state in flat per-variable arrays`): `local_var` is an `IndexVec<LocalId, u32>`, instantiation copies use epoch-stamped scratch arrays indexed by variable (no per-use map), and the freeze memo is a `Vec` indexed by variable. This is the layout the architecture specifies (Types: "flat arrays indexed by type variable, no per-variable allocation"). At 8x against B1: W3 418.28→372.73 ms (−11%); W1 98.64→95.71 ms (−3%) and W2 319.26→327.45 ms (+2.6%), both within the 6% noise. Load 1.1–1.7. 116 tests pass with the oracle.
- O1 **kept** (`perf: type variables enter the type table without hashing`): `TypeTable::push_var` adds a `Var` node without the dedup lookup and insert. Variables are unique by identity, and the freeze memo adds each exactly once, so equal types keep equal IDs; only structural nodes are hash-consed. At 8x against B2: W1 95.71→85.28 ms (−11%), W2 327.45→205.21 ms (−37%), W3 372.73→255.28 ms (−32%), load 1.2–1.4. The dedup map no longer grows by one entry per variable, so its rehashing and cache traffic shrink too. 116 tests pass with the oracle.
- O2 **kept** (`perf: node spans skip leading trivia`): `SyntaxTree::{first_significant, last_significant}` find a node's first and last significant token by skipping trivia within it, O(trivia), instead of two `partition_point` searches over `sig` for every node (13.6% inclusive on W2, 7.4% on W1). There is no layout change, and the spans are identical (the same tokens are chosen). `TokenKind::is_trivia` returns, now with a user. At 8x against O1: W1 85.28→75.29 ms (−12%), W2 205.21→165.94 ms (−19%), W3 255.28→252.45 ms (flat). Load 1.3–1.9. 116 tests pass with the oracle.
- O3a **kept** (`perf: inference iterates call arguments and SCCs in place`): `infer::expr` no longer copies each call's argument list (`to_vec`), and `infer()` no longer clones `hir.sccs`; the HIR is borrowed independently of the inference state. At 8x against O2: W1 75.29→72.60 ms, W2 165.94→161.32 ms, W3 252.45→245.03 ms (all about −3%, inside the 6% noise). Kept because it removes code, not as a measured win.
- O3b **rejected**: `SyntaxTree::children` returning an inline-buffer `Children` (8 inline, heap beyond), which removes 36,042 of W1 2,000's allocations. At 8x against O3a: W1 72.60→72.71 ms, W2 161.32→161.86 ms, W3 245.03→245.89 ms, no change. The allocator serves these short-lived small vectors cheaply; about 70 extra lines of code are not worth it. Reverted.
- O5 **rejected** (robustness, not speed): folding the high bits down in `FxHasher::finish` with `rotate_left(26)` (rustc-hash 2's finish) broke the interner's slot-spread test, since the interner takes its slot from the top bits, which the rotation fills with weaker bits. It also does not help keys like `n << 40`, whose product has zero low bits before the rotation. A full finalizer (murmur `fmix64`) would fix both, at a cost on every hash, for a hazard no current key has. Instead, `hash.rs` documents which key sets are safe under `FxHashMap` (dense integers, multi-word nodes) and which are not (keys differing only in high bits).
- O4 applied: noise threshold 6% (above).

### Final (2026-11-23, load 0.9), medians in ms, 15 runs each
| Workload | 1x | 2x | 4x | 8x | Baseline 8x | Change at 8x |
|---|---|---|---|---|---|---|
| W1 typical | 9.75 | 17.92 | 35.53 | 73.46 | 124.93 | −41% |
| W2 long line | 22.29 | 41.02 | 82.90 | 161.90 | 422.26 | −62% |
| W3 chain | 33.32 | 66.35 | 129.23 | 243.90 | 659.03 | −63% |

All three are linear in wall time; W2's superlinear wall time (cache traffic from the
interface-table copy) is gone. W1 8x is 120,000 lines in 73 ms on one thread, about 1.6M
lines/s for the whole check. Regression gate: none yet (first milestone); these numbers are
the gate for M2. 116 tests pass with the oracle.

### Milestone 1 close: regression gate (after the acceptance fixes)
At load 1.1–1.5, 8x: W1 79.49 ms, W2 165.14 ms, W3 253.52 ms. Against the final numbers above (load 0.9) W1 looked +8%, but the pre-fix commit 9836780 measured in the same conditions gives W1 76.03 ms and W3 254.86 ms: +4.5% and −0.5%, inside the 6% noise. The fixes add one header and one declaration check per file. No regression.

## Milestone 2 — corpus yield (checkpoint 1, 2026-11-23)
Snapshot 2026-11-23: 3,044 packages, 17,021 versions; 953 newest versions do not admit 0.19.1.
Candidates: the newest version of the other 2,091 packages, plus 3 git-pinned projects.
- Included: 1,902 of 2,094 (90.8%): 13,988 modules, 5,282,521 lines.
- Excluded: 184 `unfetchable` (zipball SHA-1 no longer matches `endpoint.json`, which Elm refuses too, or the repository is gone; most are dependents of ryannhg/date-format 2.3.0); 8 `glsl` (a `[glsl|` block in code, not in strings or comments).
- Fetch: 2,232 versions, 1.7 GB extracted. Oracle builds: 1,902, at 2 concurrent under `nice`; a re-run fetches and builds nothing.
- Unannotated top-level definitions (`corpus report`, from CP5): 4,905 of 256,880 (1.9%).

### M2 checkpoint 3: SIMD scans against scalar (2026-11-23)
Whole corpus in memory, release, one thread, file-local interning included: 13,988 modules,
176,517,975 bytes (5.28M lines). `lex` (std::simd scans) 1.030 s, `lex_scalar` 1.063 s:
the SIMD scans save 3%. Each scan loads a fresh unaligned 64-byte block for runs that are
usually 1–8 bytes, so little is gained; lexing alone runs at about 171 MB/s (5.1M lines/s).
Input for D4 at M2 close (keep SIMD for comments and strings only if lexing is under 15% of
lex+parse) and for CP8.

### M2 checkpoint 5: W2 re-recorded under the `u16` layout (2026-11-23, load 0.7–0.8)
Columns now wrap at 65,536 as in Elm (`layout.column.wrap`): W2's one line reaches column 1
again every 65,536 columns, so the application ends there and each wrapped piece fails as a
declaration (Syntax 1001), as Elm's would. W2 is now a Syntax-phase adversarial input.
Medians (ms, 15 runs, under the memory cap and `nice`): W2 100k 10.56, 200k 14.53, 400k 24.68,
800k 45.29 (linear; the new gate for W2). W1 8x 79.02 and W3 16k 247.74, against the M1 close
gate 79.49 and 253.52: unchanged.

### M2 checkpoint 6: canon on views (2026-11-23, load 0.7)
W1 1x 10.05 / 8x 78.57 ms, W2 100k 10.63 / 800k 44.52 ms, W3 16k 247.42 ms: within the 4% noise
of CP5 (78.57 vs 79.02, 44.52 vs 45.29). `corpus check --through syntax` (full `nuni check` of
13,988 modules, 5.28M lines, one thread, oracle results from the cache): 3.4 s wall.

### M2 checkpoint 7: adversarial workloads (S5) and a quadratic position lookup (2026-11-23, load 0.5–1.0)
Workloads `s5-<shape>-<k>x` (k = 1, 2, 4, 8), generated by the script below into
`target/perf/workloads`: 500-deep nesting in 125·k definitions; one line of 1.25·k MB (10 MB at
8x); an operator chain of 100,000·k terms; 1,000·k `else if` branches; a record of 5,000·k
fields; a `case` of 20,000·k branches. All but the line are valid Elm and give no syntax
diagnostic (canon then reports the constructs it does not lower yet, M2-D6); the line wraps
every 65,536 columns and fails in Syntax there, as Elm's does.

Medians (ms) of `nuni check`, 15 runs, under the memory cap and `nice`:
| Shape | 1x | 2x | 4x | 8x |
|---|---|---|---|---|
| nest | 6.75 | 12.43 | 23.62 | 46.02 |
| line (before) | 35.05 | 78.58 | 206.41 | 643.99 |
| line (after) | 27.43 | 46.43 | 85.96 | 164.46 |
| chain | 14.30 | 26.91 | 52.02 | 101.77 |
| elseif | 1.33 | 1.91 | 2.90 | 5.02 |
| record | 2.60 | 4.07 | 7.23 | 13.67 |
| case | 6.09 | 10.93 | 20.65 | 40.21 |

- **Line, superlinear (fixed):** callgrind on the 2x line: `LineIndex::elm_position` was 96% of
  instructions (56% rendering diagnostics, 40% in the driver), because each lookup scanned its
  line from the start: diagnostics × line length. `LineIndex` now keeps the Elm column every
  4,096 bytes of a longer line (built in one pass), so a lookup scans at most 4,096 bytes. The
  line is now linear; W2 800k fell 44.52 → 32.16 ms for the same reason. W1 8x 76.98 and W3 16k
  244.93 ms: unchanged.
- The other shapes are linear (each doubling ×1.8–2.0; `elseif` and `record` are dominated by
  start-up below 4x).

```python
# S5 adversarial workloads (milestone 2): python3 s5gen.py <workloads dir>
import os, sys
W = sys.argv[1]
ELM = open(os.path.join(W, "w1-typical-1000", "elm.json")).read()
H = "module Main exposing (..)\n\n\n"
def put(name, body):
    d = os.path.join(W, name); os.makedirs(os.path.join(d, "src"), exist_ok=True)
    open(os.path.join(d, "elm.json"), "w").write(ELM)
    open(os.path.join(d, "src", "Main.elm"), "w").write(H + body)
for k in (1, 2, 4, 8):
    # 500-deep nesting, in 125·k definitions
    put(f"s5-nest-{k}x", "".join(f"x{i} =\n    {'(' * 500}1{')' * 500}\n\n\n" for i in range(125 * k)))
    # one line of 1.25·k MB (10 MB at 8x); it wraps every 65,536 columns
    put(f"s5-line-{k}x", "k a =\n    a\n\n\nv =\n    k" + " 1" * (625_000 * k) + "\n")
    # an operator chain of 100,000·k terms
    put(f"s5-chain-{k}x", "x =\n    1" + "\n        + 1" * (100_000 * k) + "\n")
    # 1,000·k `else if` branches
    put(f"s5-elseif-{k}x", "f n =\n    if n == 0 then\n        0\n" + "".join(f"\n    else if n == {i} then\n        {i}\n" for i in range(1, 1000 * k)) + "\n    else\n        1\n")
    # a record of 5,000·k fields
    put(f"s5-record-{k}x", "r =\n    { f0 = 0\n" + "".join(f"    , f{i} = {i}\n" for i in range(1, 5000 * k)) + "    }\n")
    # a `case` of 20,000·k branches
    put(f"s5-case-{k}x", "f n =\n    case n of\n" + "".join(f"        {i} ->\n            {i}\n\n" for i in range(20_000 * k)) + "        _ ->\n            0\n")
```
- After the exact depth pass (CP7 review, load 1.2–1.3): W1 8x 78.89, W2 800k 32.66, W3 16k 245.83 ms
  (unchanged); S5 8x: nest 48.72 (+6%), chain 109.35 (+7%), line 165.70, case 40.83 ms. The pass
  is one walk of the node array plus a `u32` per node; the chain (800k nodes in one file) shows
  it most. Taken at a higher load than the table above; recheck at the milestone's guard.

### M2 checkpoint 8: `bench parse`, D4, and the oracle phase profile (2026-11-23, load 0.9–1.3)
`nuni_parity bench parse` (every included module in memory, then lex and parse on one thread,
file-local interning and the depth pass included; median of 5 runs; under the memory cap and
`nice`): 13,988 modules, 5,282,521 lines, 176.5 MB: lex 0.992 s + parse 0.197 s = 1.189 s, so
**4.44M lines/s, 148.4 MB/s** (target ≥ 1M lines/s). Lexing is **83.4%** of lex+parse.
- **D4 rule** (architecture: keep SIMD only for comments and strings if lexing is under 15% of
  lex+parse): lexing is 83%, so the rule does not apply; the SIMD lexer stays as it is.
- **Deferred to the guard pass:** lexing costs 5× parsing (178 MB/s), which is unusual for a
  lexer; profile where `lex` spends its time (interning, `NameSyms`, column bookkeeping) before
  M3 builds on it.

Oracle phase profile (`nuni_parity bench oracle-phases`, Elm in a kept work directory, its own
parallelism; logged, not gated):
| Member | modules | full build | rebuild | every module a parse error |
|---|---|---|---|---|
| NoRedInk/noredink-ui@35.9.3 | 99 | 0.36 s | 0.10 s | 0.64 s (99 reports) |
| dillonkearns/elm-pages@12.4.0 | 111 | 0.48 s | 0.10 s | 0.74 s (111 reports) |

Elm's parse-error build is slower than its full build: rendering one report per module costs
more than type checking. The rebuild (nothing changed) is 0.10 s in both.

## guard mode — milestone 2 (scope: `git diff milestone-1..HEAD`)

### Regression gate (2026-11-23, load 2.2–2.5, same harness and flags as above)
W1 1x 10.74 / 8x 79.09 ms (M1 close 79.49), W2 100k 10.15 / 800k 32.80 ms (CP7 gate 32.16),
W3 2k 35.48 / 16k 246.38 ms (M1 close 253.52): no regression. S5 at 8x: nest 47.45, line
164.98, chain 109.55, elseif 5.09, record 13.91, case 43.38 ms (CP7, before its depth pass and
at load 0.5–1.0: 46.02, 164.46, 101.77, 5.02, 13.67, 40.21).

### Profiles (callgrind, instructions)
- W1 8x: `nuni_sema::analyze` 54%, `nuni_syntax::lex` 33%, `nuni_syntax::parse` 1.2%. In the
  lexer, `significant` is 19.4% inclusive, of which `advance_elm_col` is 14.6% (544,022 calls,
  about 192 instructions each).
- S5 chain 8x: the lexer about 40% (`run` 14.4% self, `advance_elm_col` 9.5% self).

### G1 hypothesis: the column rule re-searches every `\r` range on each call
`advance_elm_col` starts with `cr_ranges.partition_point(...)` over the whole file's ranges,
and the lexer calls it twice per significant token: repeated work (W1 has a doc comment per
definition, so thousands of ranges). The lexer only moves forward and only appends ranges, so
it can keep a cursor and pass only the ranges not yet behind it; the search then sees 0–1
entries. Expected: `advance_elm_col` from about 192 to about 60 instructions per call,
W1 −8–10%, `bench parse` lexing −10% or more.
- G1 **kept** (`perf: the lexer keeps a cursor into the \r ranges`): `Lexer::elm_col` skips
  the ranges that end before its measured position once, and passes `advance_elm_col` only the
  rest. Load 2.6–3.0 (higher than the gate run): W1 8x 79.09 → 72.70 ms (−8%), W1 1x 10.74 →
  9.78 ms, `bench parse` lex 0.993 → 0.836 s (−16%; total 1.188 → 1.032 s, 5.12M lines/s).
  W2, W3 and S5 unchanged (few ranges). New oracles: `corpus_lex` and the `invariants`
  generators check every token's lexer column against `LineIndex` (a scan from the line
  start); skipping one range too many fails two generator tests (the corpus has too few `\r`
  in comments and strings to notice). 101 conformance tests and the corpus I4 pass.

### After G1 (callgrind)
W1 8x: `analyze` 60.6%, `lex` 25.6% (was 33.3%), `advance_elm_col` 2.5% inclusive (was 14.6%),
`parse` 1.3%. No frame over 20% that the plan does not explain; every workload is linear.

### Deferred to full pass
- `advance_elm_col`'s per-byte loop: 14.0% self on S5 case 8x, 9.5% on S5 chain 8x (deep
  indentation: each byte of a line's prefix is classified once, about 13 instructions a byte).
  A fast path for a stretch without `\r` (count the bytes that are not UTF-8 continuation
  bytes, SIMD or `count_ones` over 8-byte words) should cut it several times.
- `Lexer::<Simd>::run` 13.7–14.4% self on S5 case and chain: the per-token dispatch loop.
- `limit_depth` walks every node of every file (review-log CP7 round 2 N1): S5 chain and case
  8x are 7–8% slower than before CP7's depth pass. Skip it when the parser's deepest counter
  proves the tree cannot reach 512 (needs the per-level wrapper constant and a test).

### Guard audit (perf-auditor, GUARD): PASS, no blockers
Gate confirmed at load 1.2–1.5: W1 8x 71.66, W2 800k 32.75, W3 16k 246.14 ms. G1 re-measured
side by side (7e63d62 vs HEAD, 25 runs): W1 8x 80.1 → 73.3 ms (−8.5%). Every workload linear,
including five extra adversarial shapes (deep items with `Limit`, one error per declaration,
junk after an error, unclosed parentheses, CRLF W1). DHAT: no allocation per token or node in
lex or parse; W1 2000 blocks 160,728 → 96,763 since M1 (views do not allocate children).
Added to **Deferred to full pass** (auditor's O1–O6):
- per-token bookkeeping in `Lexer::significant` (31–41% inclusive on S5 chain/case, 10% on
  W1): fast column path without pending `\r`, end column from length for single-line ASCII
  tokens, skip `lines_in` for kinds that cannot hold a newline (est. −30% lexing);
- `LineIndex::new` rescans the file (10.3% on S5 case 8x): build `line_starts` from the
  lexer's newline tokens, or lazily;
- `limit_depth` (+8% wall on S5 chain 8x, memory-bound): skip via the parser's deepest count;
- reserve the lexer and parser arrays from the input size (DHAT: ~18 reallocations each,
  peak 29.5 MB for a 2.4 MB chain);
- `limit_depth`'s diagnostic scan per deep item: one merged cursor;
- canon's per-call `args` vector: push straight into `hir.extra` (M1 code).

## Milestone 2 close: full gate (2026-11-23/24)
Fuzz at the long budgets, under the memory cap: `lex_roundtrip` 1 h (5,892,701 runs, coverage
1,184), `lex_simd_vs_scalar` 1 h (6,877,066 runs, 1,904), `parse_roundtrip_wellformed` 2 h
(3,047,114 runs, 6,496; it was still finding coverage at 60 s, from about 5,900): no crash, no
artifact. Oracle mutation fuzzing (plan: 30 minutes at close): 1,000 fresh mutants (seeds
1001–1007, `negative check --spec`), judged by the oracle: 0 disagreements, 59.5% rejected at
Syntax; nothing joins the negative suite.

## Milestone 3 work

### CP2: the IR's new type variants and the name cursor (2026-11-24, load 0.9–1.2)
hyperfine, 15 runs, CP1 build (749de6e) against CP2: a second inline-`Vec` variant in `TypeNode`
cost `App` its niche (40 → 48 bytes): W3 16k 248.3 → 275.6 ms (+11.0%), memory 198.3 → 229.6 MiB
(+15.8%). Boxing `Tuple`/`Record`/`Alias` (a `const` assert keeps 40 bytes): W3 244.5 → 252.1 ms
(+3.1%, within noise), memory 198.4 → 197.7 MiB; W1 8x 71.4 → 68.2 ms (−4.5%, the name cursor).

### CP3: the parallel driver with dependencies (2026-11-24, load 0.5–1.1)
`bench.sh` now runs `nuni check DIR --through main` (the CLI defaults to `--through names`
until M4) and `nuni check` uses every core. Medians, 15 runs: W1 8x 69.98 ms (CP2 68.2), W2 800k
33.69 (M2 32.75), W3 16k 254.63 (CP2 252.1), S5 chain 8x 114.03, S5 case 8x 43.19. Side by side
against the CP1 build (25 runs): S5 chain 110.7 → 112.7 ms (+1.8%). The difference is the
dependency sources each check now reads and parses (M3-D2): a one-module project takes 3.7 ms
against 1.0 ms. A parsing worker per module made W1 7.7% slower with 24 threads (75.2 against
69.8 ms on one); one worker per 256 KiB of a wave, and phase 3 workers only for modules analyzed
past Imports, bring it to 70.8 (one thread: 71.7, within noise). `corpus check` through Syntax,
now with dependencies: 10.5 s, 436 MB.

### CP4+5: canonicalized environment and declarations (2026-11-24, load 1.1–1.6)
Side by side with the CP3 build (6988ec8), hyperfine 15 runs, `--through main`: W1 8x 71.7 →
73.6 ms (+2.6%), W3 16k 256.7 → 263.8 (+2.8%), S5 case 8x 43.6 → 46.3 (+6%), S5 chain 8x
111.3 → 134.4 (+20.8%). S5 chain is explained: canonicalization now resolves each of its 800,000
operators (milestone 1 rejected the chain unwalked), linear (1x/2x/4x/8x: 20.6, 36.8, 69.0,
135.2 ms), about 360 instructions per operator after two fixes (no allocation per operator
lookup, each operator resolved once per module: binop 49 → 36 M Ir on 1x). Interning every
scheme node into the interface table made W3 87% slower (callgrind: `TypeBuilder::copy` 39%
inclusive); the plain copy plus a dedup index built only on demand restored it. A one-module
project takes 4.6 ms (CP3 3.7): elm/core's modules are canonicalized each check (M3-D2).

### CP6: every expression and pattern canonicalized (2026-11-24, load 1.5–1.7)
Side by side with the CP3 build, 15 runs, `--through main`: W1 8x 71.9 → 77.8 ms (+8.2%), W3 16k
257.9 → 265.9 (+3.1%), S5 chain 8x 111.8 → 209.7 (+88%), S5 case 8x 43.2 → 65.6 (+52%), S5
elseif 8x 6.4 → 9.9 (+55%). The S5 shapes were rejected unwalked by milestone 1's
canonicalization; they are now canonicalized whole (the plan's work). Callgrind, S5 chain 1x:
canonicalization 97 M Ir of 284 M (about 970 per term, against 1,570 for lexing and parsing);
`node_bytes` (21 M) and `op_symbol` (20 M) scan for significant tokens per node
(`first_significant` 16 M, `last_significant` 8 M). Deferred to checkpoint 8 (speed): spans
from the tree's token positions without the scans, the per-node child vectors, and the allocations per pattern group or name (`enter`'s set, a `let_node_of` entry per `let` binding, a `TypeBuilder` per annotated function with parameters; the plan's Data layout rule).

### CP8: speed of the milestone (2026-11-24, load 1.0–2.9)
Changes, by profile (callgrind, S5 chain 1x, canonicalization inclusive): tight
`node_bytes` scans (21 → 12 M Ir), one lookup for an operator's symbol (`op_symbol` 20 → 15
M), pooled child lists instead of a vector per node, literal patterns read their token
directly, a linear duplicate check for small pattern groups, and the annotation-arity check
counting written arrows before building a `TypeBuilder` (W1: +8.2% → +2.9% against CP3):
canonicalization 97 → 81 M Ir. Tried and rejected: reserving the HIR's expression arrays from
the token count (no change on S5, W3 slightly worse).
Side by side with the CP3 build (6988ec8), `--through main`: W1 8x 74.8 → 75.2 ms (noise), W2
800k 35.2 → 34.3 (noise), W3 16k 259.3 → 272.6 (+5.1%, 30 runs), S5 chain 8x 111.8 → 206.3
(+84%), S5 case 8x 44.1 → 62.2 (+41%), S5 elseif 8x 7.0 → 10.0 (+43%). Explained, with the
plan's requirement: milestone 1's canonicalization rejected `case`, `if`, operator chains and
lets unwalked; they are now canonicalized whole (S5 chain: 268 against 170 M Ir on 1x, peak
memory 102 → 187 MB at 8x for its 800,000-term HIR), linear (1x/2x/4x/8x 20.6/36.8/69.0/
135.2 ms at CP4+5), and W3's 2.9% more instructions are its own and elm/core's
canonicalization on every check. Deferred to the full pass: canonicalization per term on
chains (operand and operator spans, the operator memo's hashing, the call nodes), and the
dedup of `ty`'s argument vectors.
Speed share (plan): `nuni check --through names` of NoRedInk/noredink-ui 35.9.3 (99 modules,
its dependencies included): 43.7 ms, against elm 0.19.1's cold full build 0.36 s (M2 phase
profile): 12%.
Review round 1 (2026-11-24, load 1.2–2.2): the rest of the gate. S5 at 8x against CP3,
20 runs: line 167.9 → 166.7 ms and nest 48.4 → 48.9 (noise); record 15.0 → 18.3 (+22%):
CP3 rejected record expressions unwalked (`canon.rs` fallback `kind => self.unsupported`, no
`canonicalize` frame in its profile), now they are canonicalized with the duplicate-field
check (`fields`, 6.1 M Ir of 30.9 M on 1x, 5,000 fields), linear (1x/2x/4x/8x 5.0/6.9/10.6/
18.0 ms). `bench parse`: lex 0.858 + parse 0.194 = 1.052 s, against 1.032 s at the M2 guard
(+1.9%, within the 2% threshold; CP2's per-token name ordinal). The share on elm-pages 12.4.0,
the profile's other member, is not measurable from the CLI: its pinned dependencies need the
harness's solution (`nuni check` reports elm/virtual-dom 1.0.6 outside its range).
Deferred, the remaining per-name allocations (plan, Data layout: "allocates nothing per
name"; review-log CP4+5 N5), to the guard pass: `ty()`'s child vector per type node,
`own_tokens`' two vectors per field access, accessor, record update, `as` pattern and record
pattern, and the collected vectors of `fields`, tuples, `if` and `exprs`.

## guard mode — milestone 3 (scope: `git diff milestone-2..HEAD`)

Environment and harness as in M3 CP8 (perf build with frame pointers, hyperfine `-N`, 20–30
runs, `--through main`); baseline is the CP8 build (`target/perf-cp8`, 251e9ad); noise 2%.

### Regression gate (2026-11-24, load 1.6–2.1), CP8 build → after cleanup (849e41d)
W1 8x 72.6 → 72.7 ms, W2 800k 35.0 → 33.7, W3 16k 260.6 → 260.9 (measured with the change
below), S5 at 8x: chain 200.1 → 202.1, case 62.7 → 63.9, elseif 9.4 → 9.5, record 18.4 → 18.5,
line 168.0 → 169.8, nest 48.5 → 49.3: all within noise. Scaling was measured linear at CP8
(chain, case, record); `bench parse` 1.052 s at CP8 and the parser is untouched since.

### Profile (W1 1000, callgrind and DHAT)
Allocator 15% of instructions; DHAT: 53,824 blocks, ~54 per definition. Largest sites:
`Infer::generic_vars` (7,001, milestone 1 code), canonicalization's collected `ExprId` and
`PatId` lists (4,240 + 4,207), `tarjan`'s per-component vectors (6,417), binding lists.

### Caches (rule: measure each with it removed)
- `Lower::ops_ok` (operator memo, CP4+5): removed, S5 chain 8x +6.9% (199.6 → 213.4 ms). The
  slow path cloned the operator's candidate list and looked its interface up again. Redesigned
  instead: `Foreign::binops` holds each operator resolved at import (`env::Binop`: function,
  associativity, precedence), so a use is one hash lookup with no copy. **Kept** (perf commit):
  S5 chain 8x 199.3 → 200.9 ms against the memo (noise), W1 and W3 unchanged; the memo is
  gone.
- `TypeBuilder::expanded`: not a cache over a slow medium but the DAG rule (an alias used
  twice in another's body is expanded once; `limits.rs`
  `aliases_used_twice_by_each_other_are_expanded_once`): exponential without it. Kept.

### Rejected
- Pooled `lower_all` (call arguments, argument lists, tuple, list and constructor patterns,
  lambda parameters straight into `extra` through a pooled list): W1 8x 76.8 → 77.3 ms, S5
  case 62.7 → 63.9, W3 272.8 → 270.9: no win beyond noise, reverted. The allocations it removed
  are not where the time goes on these workloads.

### Deferred to full pass
- The remaining per-node allocations (CP8 list: `ty()`'s child vector, `fields`, tuples,
  `if`, the `kids` copies; `tarjan`'s component vectors; `Infer::generic_vars`): the pooling
  above measured nothing, so they wait for a whole-system profile.

### Guard audit (perf-auditor): two blockers, fixed
- B1, workloads: none had more than one user module. Added (generators in
  `perf/gen/`: `mmgen.py`, `biggen.py`, `bothgen.py`, run as `python3 <gen>
  target/perf/workloads <elm.json>`; the scripts are the auditor's, reviewed): `mm-layer`
  (250k modules in 10 layers, ~6 imports each), `mm-wide`, `mm-chain` (serial chains),
  `mm-bigiface` (200 modules importing one of 2000k values), `mm-both` (100k modules
  importing one of 1000k values), each at 1x–8x; and noredink-ui with its dependencies
  (`ELM_HOME` whose `0.19.1/packages` links to the corpus sources). Noise at 1x sizes is
  4–9%, at 8x 1.3–3%.
- B2, the import scope was O(importers × interface size): `Foreign::import` built every
  imported name into hash maps with a `Vec` per entry. Redesigned (no cache): an import keeps
  its interface and explicit entries; uses binary-search `by_name` in import order; the open
  imports' operators sit in one sorted list and every operator in scope is resolved once per
  module in `finish` (a per-use resolution over imports cost S5 chain +15.7%, then +10.9%
  with the sorted list). **Kept** (perf commit), against the CP8 build: mm-both 8x 58.4 →
  24.6 ms (2.4x; instructions 1x–8x 30/49/89/172 M, linear, was 106/329/1158/4368 M),
  mm-bigiface 8x 48.3 → 20.0, noredink-ui 42.3 → 39.4 (−6.9%), mm-layer 8x 83.4 → 83.4,
  S5 chain 8x 204.5 → 204.5, W1 8x 75.0 → 74.1, W3 16k 266.9 → 266.0, S5 case 60.8 → 61.8
  (load 2.1–2.9). Order rule: conformance `names/explicit-type-replaces` fails when an
  explicit type adds instead of replacing; three `env` unit tests (from `Foreign.hs` lines
  119 and 270) fail when an explicit operator adds.

### Guard audit opportunities
- O1 (W3 16k +4.8% wall, +9.5% Ir against milestone 2; the fixed elm/core cost explains ~26
  of the 114 M Ir): two of the auditor's proposals measured and rejected against the CP8 build
  (load 1.4–1.8, 30 runs): skipping the CLI's teardown of `ProjectResult` and `Project`
  (`mem::forget`): W3 267.1 → 265.0 ms (−0.8%), W1 75.2 → 75.3; dropping un-retained typed
  IR in the worker: W3 269.2 → 267.9 (−0.5%), W1 77.6 → 74.9, mm-layer 8x 81.7 → 84.0. Both
  reverted. Deferred to the full pass: `TypeTable::intern` stores a clone of each node as
  its dedup key (index the map by `TypeId` and hash the node in `nodes`; std has no raw-entry
  API, so it needs a small custom table), and `drop_glue::<TypeNode>` from the boxed variants.
- O2 (full pass): `LineIndex::new` serially for every module, dependencies included (4.45% of
  noredink-ui's Ir, ~5% wall): build it in the parse worker or lazily.
- O3 (full pass): remaining per-node allocations (DHAT on noredink-ui: `children()` lists
  10.7% of blocks, ID collects ~10%, `tarjan` and per-definition `deps` 3.2%, `own_tokens`
  1.7%); `in_scope`'s `Vec` per bound name (a flat binding stack with a shadow chain) and
  `let_node_of` keyed by a dense ID (a flat array). Re-measure on the multi-module workloads.

## Milestone 3 close: full gate (2026-11-24)
Oracle mutation fuzzing (plan: 30 minutes at close): 1,008 fresh mutants, 84 per operator over
all twelve (seeds 2001–2012, `negative check --spec`, `--jobs 1`), judged by the oracle: 0
disagreements, 0 internal errors, 55 unjudged; the oracle rejects 62.6% of the syntax mutants
at Syntax and 82.4% of the names mutants at Imports or Names; nothing joins the suite. Two
earlier attempts were OOM-killed at the 6 GiB cap: the harness's worker queue was unbounded
(cached outcomes, each with a member's `.elmi`/`.elmo` bytes, outran the comparisons; now a
`sync_channel`, unit-tested) and two fresh Elm builds of these mutants took 2.7 + 1.9 GB and
growing.
Fuzz at the long budgets, under the memory cap: `lex_roundtrip` 1 h (5,932,558 runs, coverage
1,187), `lex_simd_vs_scalar` 1 h (5,169,457 runs, 1,914), `parse_roundtrip_wellformed` 2 h
through Names with elm/core (2,895,719 runs, 11,027), `analyze_no_panic` 2 h against elm/core's
interfaces (3,492,626 runs, 10,213): no crash, no artifact. Full gate (2e2d5d0): 41 test
binaries, conformance 176, spec coverage 0 problems, `corpus check` 13,934 (through Names
13,931, 3 unjudged), `negative check` 0 mismatches; acceptance tester ACCEPT (round 2).

## Milestone 4 work

New machine from here on (Arch Linux, kernel 7.3, after the 2026-11-24 reset): every earlier
number in this log is from the old one, so comparisons start from a baseline built and measured
here. Workloads regenerated from `perf/gen/` (byte-identical generators).

### CP1: `TypeTable` storage spike (M4-D5) (2026-11-25, load 1.2–1.6)
The view (`TypeTable::view`) makes storage private to `nuni_ir`. Tried: flat 20-byte nodes
with children in typed pools (`args`, `fields`) and constructors interned per table, the dedup
map keeping its key but no second copy of each node. Against the CP1 baseline (60b62ba),
hyperfine 30 runs, `--through main`: W3 16k 170.8 → 172.1 ms (+0.7%), W1 8x 69.7 → 67.4
(−3.3%), mm-both 8x 25.7 → 25.4, mm-layer 8x 80.8 → 80.5, mm-bigiface 8x 20.1 → 19.9,
noredink-ui 37.9 → 36.9 (−2.6%); spread 2–3%. No win beyond 2x noise: **rejected for M4** by
the decision rule, deferred to the full pass. Types are still thin at CP1 (most definitions use
something inference does not cover yet), so the guard pass re-measures it once inference
covers the language.

### CP4: record workloads (2026-11-27)
`perf/gen/recgen.py` (new): one module with a record alias of 5,000·k fields, `f : R -> R`
applied 1,000·k times in a chain and 1,000·k field accesses; `rec-closed-*` (closed alias) and
`rec-ext-*` (`R a`, extensible). All end Accept with no Limit. Inference time alone, summed
over groups (instrumented, then removed): closed 0.8 / 1.3 / 2.8 ms, extensible 1.3 / 2.5 / 4.8
ms at 1x / 2x / 4x; work 32k / 64k / 128k and 70k / 140k / 280k, exactly linear. Corrected by
the CP4 review: freezing the typed IR was still quadratic on `rec-ext` (`nuni check --through
types` 0.21 / 0.73 / 2.87 s, 96% of instructions in `freeze`: every instance's record was
flattened, re-sorted and interned anew). Records now freeze segment by segment, memoized by
(range, frozen rest): `nuni check --through types` closed 31 / 53 ms at 2x / 4x, extensible
30 / 39 / 63 ms. `dump types` is quadratic in its output on these (each definition prints a
5,000·k-field type).
What made it linear, each found by profiling the work counter per group:
- ground types shared (a nullary alias expanded once; `R a` twice in one annotation one node),
  never copied by instantiation, poisoned or linked to each other;
- a record whose fields are all ground is skipped by `occurs`, `generalize`, `generic_vars`
  and reuses its range when instantiated;
- same leading range: rows unify by their rest, before any flattening (flattening a chain
  per use was the 10k-work-per-step cost);
- the larger row kept as segments, searched from the smaller side; its unique fields are
  sub-range nodes whose groundness is inherited, not rescanned (the O(n) per access);
- definitions' quantifier lists recorded at generalization, not re-walked (a walk after a
  flatten saw another field order);
- records frozen per segment over their frozen rest, memoized (CP4 review B3).

### CP5: import workloads (2026-11-27)
Added after review: `rec-imported-poly-*` (a polymorphic 5,000·k-field record function used 1,000·k
times): Accept, 311 / 1,138 / 4,421 ms, proportional to the fields copied per use (the
per-use budget).
`perf/gen/recgen.py` adds `rec-imported-{closed,ext}-*` (the alias and `f` in `Big`) and
`mm-types-*` (200·k modules each using 50 values of one module with 1,000-field record
types). All end Accept, no Limit; `nuni check --through types` 32 / 37 / 53 ms (imported
closed), 35 / 45 / 62 ms (imported extensible, after computing "fields all ground" once per
interface table: it was rescanned per use, 77% of instructions in `ground_of`), 31 / 40 / 58
ms (mm-types, 202 / 402 / 802 modules). Recheck on the same: 2 / 4 / 8 ms on `rec-ext`
(was 13 / 45 / 175 and earlier 1.9 s at 4x): ground pairs and extension fills memoized across
uses, ground types' variable walks skipped, and substitutions binary-searched (a 10,001-field
literal record is generalized over 10,000 `number` variables, and each lookup was linear).

### CP8: workloads, budgets and the full-check ratio (2026-11-27, load 1.1–2.2)
`perf/bench.sh` over every workload from the reviewed tree (`nuni check`, through Main, 15
runs; medians, spread under 6%). Linear in k: W1 13.7 / 23.2 / 41.4 / 76.9 ms, W2 13.0 / 17.0 / 22.5 / 35.0,
W3 36.7 / 59.4 / 104 / 192, S5 case 13.8 / 22.4 / 39.5 / 66.6, chain 83.4 / 145 / 266 / 496, elseif
5.7 / 7.3 / 10.2 / 16.4, line 30.8 / 46.5 / 77.3 / 137, nest 10.3 / 16.1 / 28.3 / 49.4, record 7.6 / 11.4 / 18.7 / 33.4; mm-chain
25.4 / 44.0 / 78.6 / 150, mm-layer 22.4 / 34.5 / 64.8 / 128, mm-wide 57.4 / 103 / 197 / 395, mm-bigiface 10.3 / 11.8 / 15.8 / 22.4,
mm-both 7.3 / 9.9 / 15.3 / 26.6, mm-types 15.9 / 22.8 / 37.3; rec-closed 12.7 / 21.1 / 38.6, rec-ext 15.0 / 25.7 / 46.8,
rec-imported-closed 13.1 / 20.4 / 36.1, rec-imported-ext 15.2 / 24.4 / 43.7 (all Accept).
rec-imported-poly 297 / 1150 / 4547 ms: proportional to fields copied per use (5,000·k
fields × 1,000·k uses), as designed (the per-use budget).
Found and fixed:
- **s5-chain crashed** from 2x (an operator chain of 200,000 terms is 200,000 nested calls,
  and `Infer::expr` recursed on them; reached once `check` ran through Types by default).
  Calls are now walked iteratively (architecture, "Spines": an explicit stack over the calls in
  function and argument positions, Elm's `constrainCall` order kept), as are type-arrow
  chains (also crashing at 300,000 arrows; past 10,000 a type-depth `Limit`, before that cut
  silently by `freeze`, which now reports the `Limit` too) and `::` pattern chains (debug
  overflow at 300,000). Driver tests for each, in debug and release. A first fix that hopped
  to a fresh stack every 20,000 levels was rejected in review (CP8 B1: 99.7% of a debug stack
  per step, and frames between levels uncounted).
- **DAG let-polymorphism** (`perf/gen/letgen.py`, new): `x_k = ( x_(k-1), x_(k-1) )` from a
  ground `x_0` ended `Limit` at 15 levels (before and after CP7's `adopt`: each level's type,
  private structure with no variable, was copied at every use, doubling per level).
  Generalization now makes a definition's own variable-free structure ground (shared, never
  copied): `top-dag` / `let-dag` 10 / 15 / 20 levels 3.8 / 3.8 / 3.8 and 3.9 / 3.9 / 3.9 ms,
  Accept (driver test at 20 levels). `poly-dag` (from `\a -> a`: 2^L distinct variables, the
  architecture's exponential let-polymorphism) and the doubling form `f_k x = f_(k-1)
  (f_(k-1) x)` end `Limit` from 15 levels within the budget (28–36 ms), as I5 allows.
Full-check ratio (tracked, not gated): `nuni check` of NoRedInk/noredink-ui 35.9.3 (99
modules, dependencies from source) through Types 58.7 ms (through Names 43.7), against elm
0.19.1's cold full build 0.36 s (`bench oracle-phases`, remeasured): 16% (6.1x faster).


### Guard optimize (2026-11-27, load 0.7–2.4)
Environment as CP8: release with debug symbols and frame pointers (`target/perf`), Ryzen 9
5900X, `perf/bench.sh` (hyperfine, 15 runs, median). Noise threshold 3% (spreads 2–8%; A/B
runs of the same binary differ by up to 2.5%).
- Regression gate: every workload re-benched against CP8 (`target/perf/guard-bench.txt`).
  The raw numbers are 9–15% slower on chains and mm-wide, but an A/B against the CP8 build
  (`07eff65`, 20 runs, same load) shows no code change: W3 4000 71.9 → 71.8 ms, mm-wide 4x
  233.1 → 233.9, s5-chain 2x 162.2 → 166.2, W2 400000 25.1 → 25.0, rec-imported-ext 2x 26.3 →
  26.0, W1 8000 83.4 → 84.4 (−1.2% to +2.5%): the machine is slower than at CP8. Pass.
- Scaling: every workload grows at most 2x per doubling (fixed costs plus linear), except
  rec-imported-poly (x3.8, x3.9: fields x uses, both scaled; designed, the per-use budget).
- Profiles (callgrind, Ir): noredink-ui 1.28 G, flat (top self frame memcpy 3.7%, then
  `advance_elm_col` 3.1%, lexing, then inference's `unify`/`occurs_adjust`/`child` 1–2% each);
  inference 48% inclusive, as the design expects. rec-ext 4x, mm-types 4x, top-dag 20: flat,
  lexing elm/core on top. No frame over 20%.
- Allocations (DHAT, noredink-ui): 929,476 blocks, 221 MB; malloc + free about 8% of Ir. By
  nuni frame: FxHash map growth 10.3%, symbol vectors 7.2%, CST node vectors 6.4%, TypeId
  vectors 6.3%, `unify_record` 5.9%, `freeze` 5.4%, `alias_type` 4.0%, `tarjan` 2.8%,
  `expr`'s frame stack 2.7%, `segments` 2.7%, `members` 2.5%. Each inference site is under 1%
  of runtime: below the threshold, so no guard change.
- `break_cycles` (CP8 round 4 N1): a deep failing pair of private chains (`x_k = [ x_(k-1) ]`
  from `1` against the same from `\a -> a`, n = 1,000–8,000) ends in the work-budget `Limit`
  before failing, in time linear in n (68 / 91 / 151 / 298 ms); the repeated walk is not
  reachable on a measured path.
Audit (perf-auditor, GUARD): CHANGES REQUIRED. My scaling check judged wall time, where fixed
costs hide a superlinear term at these sizes; scaling is judged on instruction counts from now
on (`perf/gen/rowgen.py` added). Two blockers and two guard items, all fixed:
- B1, interface ground bits rescanned by every importer (`Infer::ground_bits`, importers x
  interface size; 51% of mm-both 8x): computed once by `TypeTable::freeze`. mm-both
  1x/2x/4x/8x 41/71/153/398 -> 38/59/103/197 M Ir (linear); wall within noise (parallel).
- B2, rows grown by field access (CP4 N1): a segment per access and a pairwise repeat check
  per unification, cubic and uncounted (rowsum-500 2,068 M Ir, 95% in `segments`). Segments
  now merge like a binary counter (never a ground range, which instances share), and the
  repeat check marks the shorter segments and searches the longest, counted as work:
  rowsum-500 2,068 -> 47 M Ir, 91.7 -> 6.6 ms; rowsum-1000 Accept (was Limit); rowlist Limit
  at field 484 (was 333). A first version that marked every field regressed
  rec-imported-ext 4x by 4.6x (each use scanned the shared 20,000-field range): rejected.
- O2, the CP8 cycle-breaking enlarged `unify`'s hot frame (s5-chain 1x 905 -> 922 M Ir): out
  of line and cold, 898 M.
- O1, per-use maps in instantiation (CP3 N2): one generation-stamped scratch per interface
  `TypeId` instead of a substitution map and a memo per use. s5-chain 1x 898 -> 808 M Ir,
  8x 508.6 -> 476.7 ms (-6.3%); noredink-ui 1,276 -> 1,217 M Ir, 59.1 -> 56.9 ms (-3.7%).
Gate after the changes: 46 test binaries, conformance 278, corpus and stripped checks and the
negative check byte-identical to before guard, fuzz clean.

Kept:
- `TypeTable::freeze` computes ground bits (nuni_ir; B1).
- `Infer::compact_row` and the shorter-segment `repeats` (infer.rs; B2).
- `Infer::after_failed_link`, cold (infer.rs; O2).
- `Infer::begin_import` with `imp_val`/`imp_mark` (infer.rs; O1).

Deferred to full pass:
- Rows: the occurs check walks the whole bound row at each tail binding (`bind` ->
  `occurs_adjust`, 64% of rowlist-500), so a row grown by n accesses costs O(n^2) and ends in a
  `Limit` past about 500 accesses in one definition (Elm checks occurs once per group). A
  deferred occurs check or level-bounded walk is a D6-level change.
- The repeat check still scans every shorter segment per unification (O(n) per access for a
  growing row); remembering which segments were verified would make it incremental.
- `Infer::inst` holds a `Vec` per polymorphic use; App/Tuple/record children are collected into
  a `Vec` per converted node (`import_type`, `instantiate`); `unify_record`'s per-unification
  vectors; `alias_type`'s keys (audit O6).
- Audit O3 (record fields re-sorted between rank and symbol order per use: 41% of
  rec-imported-poly), O4 (memory per variable: s5-chain 8x 645 MiB; rec-imported-poly 8x OOM
  at 6 GiB), O5 (`field_rank` sorts every symbol serially: 4.9% of mm-wide), O7 (IPC 1.81 on
  noredink-ui; the full-check ratio 5.9x is under 10x, so the architecture's risk rule applies
  at M6).
- Patterns (M5 CP3 review N2): in a column that lacks a constructor, each row of anything is
  copied into every present constructor's matrix before relevance drops it, so n present
  constructors and w rows of anything cost about 2nw cells against a budget of 64 per node; a
  1,000-constructor case of that shape ends in a `Limit` where Elm accepts (adversarial; the
  corpus has none; the test `a_spent_budget_is_a_limit_unless_an_earlier_error_decides`
  builds it). Not writing a demoted row into a kid that holds no relevant row yet would fix it.
- Earlier entries below this line still stand:
- Per-use and per-unification allocations in inference (CP3 N2, CP4 N1): `unify_record` and
  `segments` vectors (8.6% of blocks), `freeze` (5.4%), `alias_type`'s argument vectors
  (4.0%), `expr`'s frame stack (2.7%, one per outermost call), `members` in instantiation
  (2.5%); a scratch stack held by `Infer` would remove most. Together under 4% of noredink-ui.
- `break_cycles` once per failed `expect` from its two roots (CP8 round 4 N1), if a workload
  ever reaches it.
- Polymorphic chains (`x_k = [ x_(k-1) ]` from `1`, or W3's lambdas) hit the work budget at
  about 1,000 definitions: instantiation copies the chain at each use (n²/2; Elm copies too).
  Whether the budget should count a chain's copies against its size is a full-pass question
  (I5); no corpus module comes near it.

## Milestone 4 close: long budgets (2026-11-28)
Oracle mutation fuzzing: 1,003 mutants, 59 per operator over all seventeen (seeds 3001–3017,
`negative check --spec target/perf/m4-mutfuzz.toml`, `--jobs 1`), through Types: 0
mismatches, 0 internal errors, 0 not compared, 0 unjudged, 8 ledger firings (7 entries). The
oracle rejects 56.7% of the syntax mutants at Syntax, 79.0% of the names mutants at Imports or
Names and 94.6% of the types mutants at Types (15% needed each). It ran in 2.5 minutes: the
oracle's answers came from its cache, so no fresh Elm build ran. Nothing joins the suite.
Fuzz at the long budgets, under the memory cap: `lex_roundtrip` 1 h (4,613,385 runs, coverage
1,187), `lex_simd_vs_scalar` 1 h (3,930,943 runs, 1,914), `parse_roundtrip_wellformed` 2 h
(1,879,863 runs, 11,882), `analyze_no_panic` 2 h through Types (2,125,324 runs, 14,838, up
from 10,213 at M3's close): no crash, no new artifact. The two older `analyze_no_panic`
artifacts (2026-11-24 and 11-27, fixed bugs) replay without a crash.
Gate after the acceptance fixes (aad0e1d plus the refreshed `M4-CP3-R1-B1` patch): clippy 0
warnings; 51 test binaries in release with the oracle required; conformance 282 tests, exit 0;
spec coverage 0 problems; negative check 0 mismatches; corpus check through Types 13,927
modules match and stripped 10,916, unchanged; twelve re-plants, each caught. In a debug build
`elmo::nesting_up_to_the_limit_decodes_and_beyond_it_is_an_error` overflows its 64 MiB thread
(debug frames of the `.elmo` decoder at its depth limit; harness code, deleted after parity);
the gates run tests in release.

## Milestone 5 work
### CP1: the `nuni_sema` split (2026-11-28, load 1.4–1.8)
A/B of the pre-split build (4b396cc) against the split (a120975), both release with debug
symbols and frame pointers, hyperfine 20 runs, medians: w1-typical-8000 78.5 → 77.2 ms
(−1.7%), s5-chain-2x 140.2 → 140.2 (0.0%), mm-wide-4x 198.7 → 199.9 (+0.6%),
rec-imported-ext-2x 24.2 → 24.1 (−0.1%), w3-chain-4000 60.4 → 61.4 (+1.7%), let-dag-20 3.85 →
3.87 (+0.5%): within the 3% noise threshold. Corpus and stripped output byte-identical.
First-error baseline (per phase, exact matches of agreed rejections): corpus syntax 27/32,
imports 61/61, names 28/44, types 0/20; stripped syntax 22/26, imports 56/56, names 17/24,
types 0/19; negative suite syntax 182/1458, imports 132/132, names 367/670, types 68/745.

### CP3: exhaustiveness workloads (2026-11-28, load 0.9–1.2)
`perf/gen/patgen.py`, `bench.sh` (15 runs, through Main), release with debug symbols and frame
pointers. All linear in the branches or elements: case-ctor 5,000/10,000/20,000 9.6/14.8/25.4
ms; case-int-20000 16.6; case-str-20000 38.4; case-int-rep-20000 15.5 (rejected, every branch
explored); small-after-big 28.3/52.7/97.4 (scratch reuse holds); union-tuple 5,000/20,000
12.5/37.1; cons-chain 25,000/100,000 16.2/51.1; list-pattern 25,000/100,000 11.5/32.3; spreads
2.5–5.1%. Earlier workloads with the new phase: w1-typical-8000 79.2 ms (CP1 77.2, +2.6%),
s5-chain-2x 139.7 (140.2): within the 3% threshold.
Two mistakes found on the way, both fixed before these numbers: (1) the reach exploration
multiplied the components' paths on a tuple of deep patterns (finos/morphir-elm spent the I5
budget; fixed by row relevance, as `rustc_pattern_analysis`); (2) a local union's poison was
decided per constructor head, quadratic in a 20,000-constructor union (0.75 s; now once per
family, 25 ms).

## Milestone 5 guard optimize (2026-11-29, load 1.2–4.1)
Release with debug symbols and frame pointers (`target/perf`), the same box. Regression gate as
an A/B under one load (`perf/ab.sh`: 15 runs after 2 warm-ups, median; the milestone-4 build
and M5 through Types, and M5 through Main) over all 110 workloads
(`target/perf/m5-guard-ab.txt`): median change through Types +0.15%, through Main +2.2%; noise
threshold 3% (spreads 3–10% at these sizes). Beyond it, through Types:
- case-str 5,000/10,000/20,000 +24/+45/+168% (superlinear): fixed below.
- w2-longline +9 to +20% and s5-line +4.5 to +10%: a constant ~3 ms at every size.
- let-dag, mm-wide, rec-ext and others −3 to −9%; s5-case-2x +6.5% (1x −3.6%): noise.
Through Main, the new phases: linear in size, as the plan's budgets say (list-pattern
25k/50k/100k +3.9/+7.0/+12.6 ms, cons-chain +3.1/+7.2/+11.1, s5-case +2.8/+6.3/+11/+23).

Kept:
- `FxHasher::finish` rotates the state's high bits down (as rustc-hash 2); `hash_bytes` keeps
  the raw state for the interner, which slots by the top bits. Evidence: case-str-20000, 45% of
  Ir in the literal pool's `HashMap<(bool, Vec<u8>), u32>` (`rustc_entry`, `insert_no_grow`):
  `"s0"`..`"s19999"` fell in 10 distinct low-bit slots of 32,768 (14,000+ after). A/B, load
  1.7–2.3: case-str 5,000/10,000/20,000 −12.5/−17.7/−52.8%; w1-typical-8000 −1.3%, mm-wide-8x
  +1.5%, mm-both-8x +0.7%, mm-bigiface-8x −0.6%, s5-chain-8x +0.6%, rec-imported-poly-4x +1.5%,
  w3-chain-16000 −0.3%, let-dag-20 −0.7%, case-ctor-20000 +2.1%, w2-longline-800000 −2.4%,
  s5-line-4x −0.9%: within noise. Gate: 59 binaries, conformance 326, negative suite, corpus and
  stripped 0 mismatches with unchanged first-error counts (no output depends on hash order, I12).

Rejected:
- A scratch stack for the Patterns check's `poisoned` (DHAT, case-ctor-20000: 20,000 of its
  52,568 blocks, one `vec![p]` per row). Through Main, 25 runs each, load 1.9–2.0: case-ctor-20000
  +2.3%, case-int-20000 +0.1%, union-tuple-20000 −1.7%, s5-case-8x +0.7%: no win (80 KB of
  4-byte blocks); reverted.

Explained, not changed:
- w2-longline and s5-line through Types: a constant ~15 M Ir (about 3 ms) at 100,000 and 800,000
  alike (107.2 → 122.4 M Ir, 410.8 → 425.8 M). Their main module is rejected at Syntax (Elm's
  16-bit column); M4 analyzed it against no imports, M5's recovery (S3) resolves them, so
  elm/core's 13 modules are lexed, parsed and typed (`lex` called once in M4, 13 times in M5;
  corrected by the guard audit). Required by the plan; w1-typical, which loads elm/core in both,
  moves 107.9 → 108.4 M Ir (+0.5%).
- The new phases' cost is linear (above). Profiles (callgrind, through Main): list-pattern-100000
  `Space::head` 10.4% and `Matrix::split` 8.7% + 3.3% (the exploration, per element);
  union-tuple-20000, s5-case-8x and case-int-20000 flat (lexing and `advance_elm_col` on top,
  `head` 2–4%). No frame over 20%. Allocations (DHAT): list-pattern-100000 12,302 blocks, 41.4
  MB (inference's `fresh` 10.7 MB); case-ctor-20000 52,568 blocks, 48.4 MB (CST `children` 21,031,
  `poisoned` 20,000).

Scaling, on instruction counts (callgrind, through Main, after the hasher fix), per doubling:
case-ctor 74/131/249 M (x1.77, x1.90), case-int 47/78/140 (x1.64, x1.80), case-str 52/87/158
(x1.68, x1.81), case-int-rep 46/76/136 (x1.64, x1.78), small-after-big 289/562/1,099 (x1.94,
x1.95), union-tuple 116/217/417 (x1.86, x1.92), cons-chain 162/306/588 (x1.89, x1.92),
list-pattern 119/220/424 (x1.85, x1.92): linear.

Audit (perf-auditor, GUARD): CHANGES REQUIRED, two blockers, both fixed:
- B1, rows of anything copied into every present constructor's matrix when the column misses one
  (n·w cells: x3.75/x3.87 per doubling at n = 50/100/200, a `Limit` from n = 400 where Elm
  accepts). The fix I had logged (skip a kid with no relevant row yet) was unsound. Kept:
  the reach copies a row of anything into a kid only up to the kid's last relevant row
  (relevance only falls going down, so a later row is never reached there and shadows nothing
  relevant); witnesses copy every row. `missing-then-wild` (perf/gen/patgen.py) 1,000/2,000/
  10,000: 52/90/374 M Ir, Accept (linear); the test that needed the old blowup to reach the
  budget now uses the shape with every constructor present (n·w there is inherent: Elm's
  `isExhaustive` and rustc pay it; I5's `Limit` stands). A/B through Main against 7df4c49: the
  other pattern workloads within noise.
- B2, the matrix layout against the plan: the row origin is inline (plan amended: a row moves
  as one block); the head table did not conform (per `Hir::heads`, an `Int` map lookup in
  every `Space::head`, called about four times per cell per level). Kept: a per-`PatId` head
  table, aliases resolved once. A/B through Main, 20 runs, load 2.3–2.5: list-pattern-100000
  −8.6%, cons-chain-100000 −8.8%, s5-case-8x −7.9%, union-tuple-20000 −2.8%, case-int-20000
  −1.8%, w1-typical-8000 −1.2%, case-ctor-20000 +1.5% (noise).

Deferred to full pass:
- O1, the literal pool's second copy of each literal (case-str-20000 +19 M Ir through Types over
  M4, about 955 Ir per string pattern: `literal::text`, the map's key `Vec`s, rehash): writing
  the text onto `literal_bytes` and looking it up by slice needs a raw table (`hashbrown`, an
  external dependency outside `nuni_parity`, or a hand-written one); estimated −8% on that
  adversarial workload, nothing on realistic code.
- O2, the spine constant: about 2,600 Ir per element of a list or `::` chain in the Patterns
  phase (`split` 827 Ir per call on 1–3-row matrices); a single-kid split in place.
- O3, `Space::head` per cell: now one table read, but still about four per cell per level.

## Milestone 5 close: long budgets (2026-11-29)
Fuzz at the long budgets, under the memory cap: `lex_roundtrip` 1 h (4,764,855 runs),
`lex_simd_vs_scalar` 1 h (4,341,889), `parse_roundtrip_wellformed` 2 h (297,111),
`analyze_no_panic` 2 h through Main (2,019,052): no crash, no new artifact; the two older
`analyze_no_panic` artifacts replay without a crash.
Oracle mutation fuzzing: 1,050 mutants, 50 per operator over all twenty-one (seeds 5001–5021,
`negative check --spec target/perf/m5-close/mutfuzz.toml`, `--jobs 1`), through Main: 0
mismatches, 0 internal errors, 0 not compared, 0 unjudged, 8 ledger firings; 4,502 modules
match. The oracle rejects 60.3% (syntax), 80.4% (names), 95.2% (types) and 84.0% (patterns)
of each stratum's mutants in its phase. Nothing joins the suite.
Re-plants: two M5 patches no longer applied after cleanup and guard and were regenerated. With
only the relevance bit removed, M5-CP3-F1's reduced test (a 3-tuple) still passed, while the
corpus's `Morphir.IR.SDK.Maybe` hit the budget and blocked 97 modules behind it (98
mismatches, 2 not compared). Demotion and the per-kid last-row cut cover the tuple; the module's
own shape, a list of four deep patterns, needs the bit too. The test now checks that shape, and
`M5-CP3-F1-bit` re-plants the bit alone; seventeen re-plants, each caught.
Regression gate: `perf/ab.sh` milestone-4 against HEAD over all 113 workloads
(`target/perf/m5-close/ab.txt`), **partly under load** (1.6–8.6; above 4 for about 30 of them):
median through Types +0.3%, through Main +2.3%. Beyond the 3% threshold through Types, as at
the guard: `case-str` +0.9/+1.4/+3.2 ms at 5,000/10,000/20,000 (the literal pool's second copy,
O1, deferred); `w2-longline` +2.2 to +3.1 ms and `s5-line` +3.1 to +5.4 ms at every size, a
near-constant cost; the rest (`s5-chain-8x` +6.7%, `case-int-10000` +6.2%, `mm-layer-1x` +6.0%
and smaller) within twice their 4–8% spreads, several at load above 4.

## Milestone 6 work
### CP3: baseline, trace and scaling (2026-11-29, load 1.6–4.0)
Ryzen 9 5900X, `target/release` binaries; `nuni_parity bench` (10 runs after 2 warm-ups per
command, a load wait before each batch, medians) at CP3's tree, the gate's first full
run. Elm runs `unshare -rn elm-<v> make <every module> --output=/dev/null` cold in its own home;
nuni runs `nuni check` on the 0.19.1 work copy.

| Project | 0.19.1 | 0.19.2 | 0.19.3 | nuni | ratio | nuni peak / release peak |
|---|---|---|---|---|---|---|
| noredink-ui | 307.5 ms | 278.8 | **273.7** | 56.0 ms | 4.9x | 62 / 1,299 MiB |
| elm-pages | 429.9 | 387.8 | **387.1** | 77.6 | 5.0x | 76 / 1,436 MiB |
| elm-spa-example (not gated) | 118.1 | 113.0 | **108.5** | 21.1 | 5.2x | 14 / 252 MiB |
| mega (159,002 lines) | 931.5 | **867.9** | 943.1 | 80.0 | 10.9x | 118 / 3,373 MiB |
| noredink-ui, one thread | 648.3 | 557.8 | 579.5 | 138.3 | 4.0x (to 0.19.2) | |

Memory passes everywhere by 11–29x. Speed fails on the two mid-size gate projects. `mega`
passes: nuni's throughput is fine, and the deficit is fixed per-check cost.

Trace (`NUNI_TIMINGS=1`, median of 20 runs, ms; busy is the jobs' summed time):

| Project | outside main | load | parse (busy, threads) | resolve | analyze (busy, threads) | finish | output | total |
|---|---|---|---|---|---|---|---|---|
| noredink-ui | 4.1 | 8.0 | 16.0 (45.8, 8) | 2.0 | 19.4 (134.2, 24) | 6.0 | 0.2 | 51.9 |
| elm-pages | 7.6 | 10.4 | 18.8 (56.6, 8) | 2.6 | 30.9 (160.6, 24) | 7.0 | 0.2 | 70.0 |
| mega | 8.3 | 12.8 | 20.7 (111.1, 15) | 3.3 | 23.8 (347.0, 24) | 10.5 | 0.4 | 71.7 |
| elm-spa-example | 1.3 | 1.8 | 7.2 (8.2, 2) | 0.4 | 8.9 (22.5, 24) | 1.2 | 0.1 | 19.8 |

The phase walls sum to `total` within 1% on each. On noredink-ui the 28 ms budget is spent
by load, parse, resolve and finish alone (32 ms), all serial or wave-bound: parse runs at
busy/wall 2.9 on 8 threads (the waves), and load and finish are single-threaded. Ranked for
CP4/CP5 by share of the noredink-ui run (56 ms): analyze 35%, parse 29%, load 14%, finish 11%,
outside main 7%, resolve 4%.

Scaling (`perf/scaling.sh`, callgrind Ir, every size parameter doubled together; bound 2.3x;
each family keeps one verdict set at every size: s5-line `rejected (syntax)`, w3-chain and
listchain `limit`, the rest `ok`): s5-nest 1.79/1.87/1.94; s5-line 1.77/1.87/1.93; w3-chain
(chained lambdas) 1.78/1.87/1.93; listchain (100,000 definitions at 8x, each wrapping the last
in `List`; the review's catch: no generator made it) 1.94/1.97/1.99; s5-chain
1.96/1.98/1.99; s5-elseif 1.48/1.64/1.79; s5-record 1.68/1.85/1.91; rec-imported-closed
1.88/1.95/1.96; rec-imported-ext 1.89/1.95/1.98; s5-case 1.86/1.91/1.96; chain10k (10,000
modules at 8x) 1.92/1.97/1.98; importers (1,000 importers of 10,000 values at 8x)
1.68/1.81/1.91. Per importer, the interface alone doubling: 143,127 / 143,238 / 143,400 /
145,694 Ir (x1.001/1.001/1.016; bound 1.10). poly-dag-20 and let-double-20 end in `limit`.
No CP5 item from scaling.

### CP4: one pool, pipelined discovery, parallel loading (2026-11-29, load 1.0–2.1)
Trace (`NUNI_TIMINGS=1`, median of 20, ms) after CP4, against CP3's:

| Project | load | parse (busy, threads) | resolve | analyze (busy, threads) | finish | total (CP3) |
|---|---|---|---|---|---|---|
| noredink-ui | 4.0 (8.0) | 6.5 (86.4, 24) (16.0) | 2.1 | 18.5 (133.0, 24) | 5.9 | 37.7 (51.9) |
| elm-pages | 4.8 (10.4) | 7.6 (111.7, 24) (18.8) | 2.7 | 31.5 (160.8, 24) | 7.1 | 54.5 (70.0) |
| mega | 5.8 (12.8) | 10.7 (178.1, 24) (20.7) | 3.2 | 23.8 (342.0, 24) | 10.0 | 55.4 (71.7) |
| elm-spa-example | 1.0 (1.8) | 2.3 (8.5, 5) (7.2) | 0.5 | 8.6 (21.5, 24) | 1.3 | 13.8 (19.8) |

Changes: phase 1 is one crawl (`crawl.rs`): a parse job resolves its imports and queues what
it reaches, workers start as work appears; the loader walks each package and reads each file
in parallel. Every job is under `catch_unwind`, and a panic outside one stops the pool.
- Parsing every file up front (no import chain) was tried: parse 6.0–7.6 ms against 6.8–7.4,
  not kept; the crawl still never reads a module nothing imports.
- Thread count, whole check on noredink-ui: `--jobs` 4 48–52 ms, 8 35–39, 12 33–34, 24 (the
  default) 37–39. SMT siblings slow the jobs: parse busy doubles from 8 to 24 threads.
- First A/B against milestone-5 (119 workloads): small workloads +5–17% (let-dag-15 +17%,
  top-dag-20 +16%), from thread starts in the loader and the crawl; `--jobs 1` was faster on
  each. Fixed by starting a worker only for 64 KiB of queued source per running worker, and
  by sizing the loader's passes; then rec-imported-* +5–12% (two large roots parsed one after
  the other: the first worker started only after a job): fixed by considering a start when a
  job is taken too.
- Final A/B (`perf/ab.sh`, through main, 15 runs, 119 workloads, load 1.3–4.6): median −1.2%;
  over 3% only mm-wide-4x, mm-bigiface-8x, let-double-15 and s5-case-8x, re-measured at load
  1.1: −0.7%, −1.2%, −2.7%, +2.1% (s5-case-4x +2.9%). Faster: mm-types-1x −19.7%,
  mm-both-8x −19.1%, mm-layer-1x −17.2%, chain10k 1x/4x −14.2%, importers-4x −13.5%,
  mm-chain-1x −12.3%, mm-bigiface-1x −11.7%.
Gates unchanged: 61 test binaries; conformance 326; negative suite, corpus 13,927 and stripped
10,918 with 0 mismatches and the same first-error counts; fuzz 60 s per target clean.

### CP5: the gate, profile-led (2026-11-29, load 1.4–2.8)
Kept, one commit each (noredink-ui trace `total`, medians of 20, or whole-process hyperfine):
- Line indexes built in the parse jobs, not serially in `finish` (`8a9e6f5`): finish 6.3 → 3.9 ms.
- The typed IR freed by the analysis worker unless retained (`f3ddefb`): finish 3.9 → 0.8 ms.
- `nuni check` defaults to the physical cores (`88f7c29`): SMT siblings slow the jobs (12
  threads 30.9 ms, 24 threads 33.4); total 33.5 → 30.1 ms; elm-pages 50.7 → 44.2, mega 55.4 → 44.1.
- The CLI leaves its result to the process exit (`48ab5d6`): 36.8 → 34.6 ms (whole process,
  40 runs, A/B against the previous binary).
Rejected: mimalloc as the binary's global allocator (spike, A/B, 30 runs): noredink-ui +9.0%,
elm-pages +2.0%, mega +1.9%. Waking one worker per queued job (CP4 review N1): no change.

`bench` after the four (load 1.8–1.9): noredink-ui 33.5 ms, 8.7x (CP3 4.9x); elm-pages 48.2 ms,
8.2x (5.0x); mega 49.3 ms, 18.1x (10.9x); elm-spa-example 12.8 ms, 8.7x. Peak RSS 43–85 MiB.

Where it stands (noredink-ui, ms): load 4.2, parse 6.7, resolve 2.0, analyze 16.2, finish 0.7,
outside main about 4 (a bare `nuni --version` is 0.64 ms: the rest is exit-time teardown).
- Analysis is chain-bound. Per-module times on one thread: noredink-ui 278 modules, 76.6 ms
  in all, the longest import chain 11.2 ms over 21 modules (Css 2.7, Nri.Ui.UiIcon.V2 2.0);
  elm-pages 377 modules, 93.2 ms, the chain 21.2 ms over 23 (Test.PagesProgram alone 8.1 ms,
  Pages.Internal.Platform 3.7, Char.Extra 2.1). In parallel, busy time is about 1.4x the
  one-thread sum (contention).
- A schedule simulation from logged parse-completion times and analysis times (12 workers,
  validated: its barrier model ends within about 3 ms of the measured end): starting each
  module's analysis when it and its imports are done, instead of after the phase-2 barrier,
  ends analysis 7.5–8.6 ms sooner on noredink-ui and 5.1–7.4 ms on elm-pages.
- Instruction profile of elm-pages (1.44 G Ir): flat; malloc and free about 8%, memcpy 4%,
  `advance_elm_col` 2.9%, the lexer's scalar path 2.0%, inference's unify/occurs/child 1–2%.

## E1 CP2: the self-snapshot's size and time (2026-11-29)
`nuni_parity self-snapshot record --jobs 4`, release, at 6c49b25 (load under 4): 163 s wall, peak
RSS 2.07 GiB (`bench-exec`). Entries per set, which decide the size rule (1 GiB):

| Set | Projects | Entries | Time | Store |
|---|---|---|---|---|
| conformance | 326 | 0.6 MB | 0.4 s | entries |
| bank | 1,200 | 7.6 MB | 2 s | entries |
| adversarial | 5 | 0.3 MB | 0.04 s | entries |
| negative | 3,467 | 995 MB (0.93 GiB) | 24 s | entries |
| corpus | 1,894 | 1.25 GB | 18 s | digests only |
| stripped | 1,894 | 1.21 GB | 18 s | digests only |
| fuzz | 88,744 | 980 MB (0.91 GiB) | 101 s | entries |

- Fuzz rule (minimize if over 30 min at `--jobs 4`): 101 s, so the frozen copy is the whole
  corpora. The manifest holds one digest per fuzz target, not per input (88,744 lines would be
  about 4 MB): 498 KB, 8,788 digests.
- Negative and fuzz sit 7–9% under the limit; growth past it moves them to digests only, which
  the manifest's `stored` list records (drill-down then goes through the baseline's build).
- Two recordings at c7c7ac4 and 6c49b25 gave the same 8,788 digests.

## E1 CP4: the gate profile, and the snapshot at format 2 (2026-11-29)
- `[profile.gate]` (release with debug assertions and overflow checks): `corpus check` 55 s
  against release's 51 s (1.08x, under the plan's 3x rule, same result), so `self-snapshot
  check` runs under it too; the whole snapshot under gate: 182 s, clean. Load 2.4–3.7.
- Format 2 (interfaces recorded), at 21e97c1: entries conformance 0.66 MB, bank 8.75 MB,
  adversarial 0.50 MB, negative 1,051 MB (0.98 GiB, stored, 2% under the limit), corpus 1,318 MB,
  stripped 1,270 MB, fuzz 1,083 MB (1.01 GiB: now digests only). The E1 CP2 table above is
  format 1.

## E1 close (2026-11-29)
E1 changed no code on the `check` path (the dump moved into `nuni_syntax`; tests only), so guard
is the regression gate alone. `perf/ab.sh` milestone-6 against HEAD, 15 runs, load 1.6–2.9:
w1-typical-8000 −1.8%, s5-chain-8x +0.7%, chain10k-8x −1.0%, importers-8x +0.3%,
mm-bigiface-8x −2.8%, case-ctor-20000 +1.3%, listchain-8x −0.5%, big-alone-8x −0.5%: all within
the spread (≤5.0%). `perf/scaling.sh`: every workload at most 1.99x per doubling. Fuzz:
`lex_roundtrip` and `lex_simd_vs_scalar` 1 h each, `parse_roundtrip_wellformed` ~45 min (stopped
by the new close rule), `analyze_no_panic` 10 min (174,219 runs): no findings.

## E2 CP5: the self-snapshot at format 3 (2026-11-30)
Format 3 adds a `listing` entry per listed module and an `exit` entry per project
(`<project>`). Store at ba18f69: negative 1,058,571,731 bytes of entries (stored; 1.4% under
`STORE_LIMIT`, 1 GiB, against 2% at format 2), corpus 1,324 MB, stripped 1,275 MB, fuzz
1,100 MB (digests only); bank 9.55 MB, conformance 0.90 MB, adversarial 0.50 MB. `fuzz.modules`
grew from 8.6 MB to 16.5 MB (each one-module fuzz project gains a `<project>` digest). The next
format that grows entries will move `negative` to digests only.

## E2 guard and close (2026-11-30)
The record and the pool are on the measured path. `perf/ab.sh` milestone-E1 against a1f7d90, 15
runs, load 2.0–3.7, 20 workloads: −11.9% (chain10k-8x, old spread 16.6%) to +2.9%
(big-alone-8x), every one within its spread; let-dag-15, which leaned positive at CP2, +0.8%.
`perf/scaling.sh`: at most 1.99x per doubling. `nuni_parity bench` (load 1.2–3.3; exit 1, the
known bar from milestone 6): noredink-ui 31.2 ms, 9.6x (M6 close 8.7x); elm-pages 49.3 ms, 8.3x
(8.2x); mega 51.2 ms, 17.1x (18.1x); elm-spa-example 13.3 ms, 8.2x; peak RSS 11.7–84.7 MiB.
No change to the speed or memory of a check.

## E3 guard (2026-11-30)
E3 changed code on measured paths (canon's SCCs, the HIR's range readers, the type builder)
but added no workload. `perf/ab.sh` milestone-E2 against c445bb7+cleanup (cf27d04), 15 runs,
load 3.4–4.1, 22 workloads (letgen, mmgen, scalegen, W1, S5 chain and record, rec-ext): −10.1%
(w1-typical-8000, spread 8.0%) to +6.8% (s5-chain-8x, spread 4.8%); s5-chain re-measured alone
(load 2.9–3.3): 8x −0.6% and −1.8% (spread 2.6–2.9%), 4x −0.9%: noise. Every other workload
within its spread. `perf/scaling.sh`: at most 1.99x per doubling, per-importer flat
(x0.994–x1.018). No guard change, no audit (the guard changed no code).

## E4 CP1: the scalar scans only
`perf/ab.sh` milestone-E3 (f9c62be) against 836ec79, median of 15 runs, load 3.1-3.8 (output
`target/e4-cp1/ab.txt`). Through `syntax`: w1-typical-1000 -0.4%, w1-typical-8000 -2.3%,
w2-longline-800000 -2.9%, s5-line-8x -9.2%, s5-case-8x +0.7%, s5-record-8x +0.9%, s5-nest-8x
+3.3%, s5-chain-8x +3.0% (spreads 2.9-9.8%). Through `main`: w1-typical-1000 +0.8%,
w1-typical-8000 -3.0%, w2-longline-800000 -3.4%, s5-line-8x -3.5%, s5-case-8x +4.3% (spread
3.8%). All inside the plan's 5% rule.

`nuni_parity bench parse` (the corpus, one thread, median of 5 runs per round, old and new
alternating for 3 rounds; `target/e4-cp1/bench*.txt`): milestone-E3 against the scalar scans
(3da7223) at load 1.6-2.0: lex 0.850 → 0.898 s (+5.6%), lex+parse 1.048 → 1.094 s (+4.4%;
rounds 1.056/1.084, 1.048/1.094, 1.041/1.110). The same pair at load 3.4-3.6 read +6.1% and
+4.4%. The workload is within the 5% rule; the lexing phase alone is just over it, so it was
investigated as the plan's risk rule asks. Tried and rejected: the four long-run scans
(spaces, line ends, comment and string bodies) eight bytes at a time in a `u64` (SWAR, safe and
portable). Copying every word into a buffer was slower (lex +9% against E3); loading whole
words directly reached +2.7% against E3 in one run, but head to head against the plain loop
under one load it was the same within noise (lex 0.886/0.887/0.886 s plain against
0.890/0.877/0.873 s SWAR), so it was reverted: the gain D4 measured is in single-instruction
classification of short runs (1-8 bytes), which neither scalar form reproduces. Accepted as
the price of one set of scans (owner, "only one should survive"; D4 superseded).

## E4 CP4: accessors through the shape table

`perf/ab.sh` CP3 (a9232bd) against CP4 through `main`, median of 15 runs (outputs
`target/e4-cp4/ab*.txt`; callgrind on w1-typical-1000, `target/e4-cp4/cg/`). With every
accessor binding the whole node (`shape::bind`), W1 read +8.7% (1000) and +8.6% (8000):
105.1M instructions became 115.7M, all of it in `bind` reached from canonicalization, which
asks a `ValueDecl` for four items and so walked each one, tokens included, four times.
Replaying a validated small node's bindings instead of matching it twice, and then binding a
clean tree in one unvalidated pass, left W1 at +5-6%: the cost was the walk itself, not the
validation.

Kept: `shape::nodes`. When the node kinds of the asked items are no other node item's (computed
once per shape, `Automaton::node_kinds`, and once per accessor, a static `shape::Pick`), a tree
without errored items (`Node::ERRORED_ITEMS` on the root) binds them by child kind alone,
stopping at the first hit for a single item: the old code's scan. Debug and gate builds compare
it with `bind` on every call (the gate's self-snapshot: no disagreement). The cleanliness
signal is a flag in the tree, not `tree.diagnostics`: the driver moves the diagnostics out,
which made the first version bind recovered trees strictly (the gate caught it; a views test
now covers it). Result: 107.3M instructions (+2.1%); wall clock at load 1.3: s5-line -0.7%,
s5-case -0.2%, s5-record +2.6%, W1 +2.6% and +1.5%; W1 again at load 2.9: +0.1%, +0.8%
(spreads 2.8-5.3%). Within noise.

Kept: `bind`'s `KEPT` replay (the strict bindings of a node of at most 16 elements, kept
during the validating pass and replayed) serves trees with errored items, since a clean tree
binds in one pass. E4 cleanup tried two strict passes instead: callgrind through `main` on
w1-broken-1000 (w1-typical-1000 with a broken declaration appended) +4.8% (117.3M to 122.9M),
W1 unchanged. Reverted.

## E4 guard (2026-12-04)

Environment: Ryzen 9 5900X (24 threads), 62 GiB (54 available), Arch Linux; idle load
0.7. Builds: `cargo build --release` with `CARGO_PROFILE_RELEASE_DEBUG=true` and frame
pointers, milestone-E3 (f9c62be) in a scratch worktree against E4 (ea4ac99 then d3bbb44).
`perf` is not installed: instruction counts come from callgrind. Outputs in
`target/e4-guard/`.

**Regression gate**, `perf/ab.sh` E3 against E4 through `main` on 29 workloads (the plan's
W1, W2, S5 set and the largest size of every earlier family; load 1.1-2.6, spreads up to
14%): most within ±4%; faster s5-line-8x -6.5%, cons-chain-100000 -6.7%, w2 -3.2%. Five read
over the noise and were checked by instruction counts (callgrind through `main`):
w1-typical-1000 +6.4% wall, +0.31% instructions; s5-elseif-8x +6.9% / -0.93%; mm-wide-8x
+6.7% / -0.22%; top-dag-20 +19% / +4.86%; let-dag-20 +5.9% / +5.12%; also s5-nest-8x +3.8% /
+5.56%, mm-chain-8x -0.36%, rec-ext-8x -0.43%, s5-case-8x -0.06%. The dag workloads' +0.82M
is a fixed cost (17M runs) and is lexing elm/core (`Lexer::run` +0.44M): the scalar scans.
s5-nest-8x (500,001 nested parentheses): `Lexer::run` +12M (scalar scans) and accessors +9M
net (`EParen::inner`, 500,083 calls, one per paren, ~57 instructions each through
`shape::nodes` against a direct child read in E3): linear, 1.7%, deferred.

**Scaling** (`perf/scaling.sh`, E4): every family at most 1.99x per doubling (limit 2.3x);
per-importer cost x1.010 at 8x; poly-dag-20 and let-double-20 end in `limit`. Conformance,
the walk and the accessors are linear.

**`nuni_parity bench parse`** (the corpus, 13,934 modules, 5.25M lines), E3 against E4
alternating, 3 rounds, load 2.9-3.9: lex 0.886-0.900 s against 0.959-0.975 s (+7.6 to
+8.8%), lex+parse 1.100-1.120 against 1.179-1.197 s (+6.5 to +7.5%), over the plan's 5%.
Investigated by instruction counts of the same bench at each checkpoint (callgrind, the
whole run: 5 timed runs and the corpus load):

| | total | lexer | everything else |
|---|---|---|---|
| E3 | 85.53G | 60.40G | 25.13G |
| CP1 (3da7223) | 89.22G (+4.31%) | 64.32G (+6.5%) | |
| CP4 (2b18936) | 89.07G | | |
| CP5 (5c08111) | 89.43G | 64.53G (+0.33% on CP1) | 24.90G |
| CP6 (dde1cab) | 89.71G | 64.53G | 25.18G |
| ea4ac99 (cleanup) | 89.67G | 64.53G | 25.14G |
| d3bbb44 (this guard) | 89.42G (+4.55% on E3) | 64.50G | 24.93G |

The lexer is CP1's accepted price (+6.5% instructions; recorded at CP1 as +5.6% wall) plus
0.33% from CP5's line-by-line pass. CP6's parser rework cost 280M; one change recovered it:

- Kept: `parse/mod.rs` `expect`/`expect_word` inline (`eat || absent(msg)`) with one
  `#[cold] absent` for recovery (d3bbb44). Evidence: CP5 to CP6 self cost `expect` +140M,
  `expect_word` +68M (new), both out of line. Bench 89.67G to 89.42G (-245M); everything but
  the lexer back to CP5 (24.93G against 24.90G).
- Rejected: the parser combinators generic over `impl Fn` instead of `fn` pointers (the
  calls were indirect: `starts_type_term` out of line, `applied` +35M over the two functions
  it replaced): -50M (-0.06%), under the threshold. Reverted.

The wall-clock gap above the instruction gap (+7% against +5.7% for lex+parse before the
fix) is the scalar lexing loops' lower IPC and the high load; it needs `perf stat` to split.

Deferred items: see "E4 guard: audit and fixes" below (the accessor cost was fixed there).

### E4 guard: audit and fixes

The perf-auditor (GUARD) returned CHANGES REQUIRED: B1, one broken declaration put every
accessor of the file on the validating path (`ERRORED_ITEMS` was one root bit): s5-nest-8x
with a broken declaration +45.2% instructions against E3, w1-broken-1000 +7.3% (the guard
had compared w1-broken only between E4 variants); O1, the clean-tree accessor at ~65
instructions per call against E3's 17 (clean s5-nest-8x +8.7% wall). Fixed:

- Kept: `Node::IN_ERRORED` on every node of an errored item, read per node by
  `shape::clean` (42f75d3). Broken s5-nest-8x +45% to +5.66% against E3 (as the clean file);
  w1-broken-1000 +7.3% to -0.18%; broken s5-case-8x +0.36%.
- Kept: `Pick`'s item kinds computed at compile time (`node_leaves`, a `const fn`; the
  `OnceLock`, `kinds_of` and `Automaton::node_kinds` gone) (1b7347f): let-dag-20 and
  top-dag-20 -2.3% (the first accessor no longer builds every automaton), others -0.2 to
  -0.3%.
- Kept: `shape::nodes` by-kind path `#[inline]`, the binding path `nodes_by_binding`
  `#[inline(never)]` (ae682c6): s5-nest-8x -2.12%, w1 -0.4%, mm-chain-8x -0.65%.

After (callgrind through `main`, against E3): s5-nest-8x +3.07% (the scalar lexer +2.3
points, accessors +0.8), w1-typical-1000 -0.57%, w1-typical-8000 -0.99%, w1-broken-1000
-0.48%, s5-case-8x +0.38%, mm-chain-8x -1.27%, let-dag-20 and top-dag-20 +2.48% (lexing
elm/core). Wall clock (`perf/ab.sh`, g-e3 against g-fin = ae682c6, load 2.2-3.4, spreads
1.8-5.4%): every workload within noise: w1 -0.2/+0.1%, w2 -3.9%, s5-nest -0.6%, s5-case +1.7%,
s5-line -8.2%, s5-elseif +1.1%, mm-wide +0.6%, mm-chain +2.3%, let-dag +0.7%, top-dag +2.5%,
w1-broken -0.2%, s5-nest with a broken declaration +3.5% (spread 2.4%). Gate at ae682c6:
release suite 71 binaries, 423 passed; self-snapshot 0 differences; negative check 0
mismatches; fuzz 60 s each (seeded) clean. Scaling unchanged in shape (the auditor's broken
copies of the S5 shapes: at most 1.99x per doubling).

`nuni_parity bench parse` after the fixes, g-e3 against g-fin alternating, 3 rounds, load
2.8-3.4: lex 0.839-0.840 s against 0.899-0.908 s (+7.2 to +8.1%), parse 0.192-0.194 against
0.198-0.199 s, lex+parse 1.032-1.033 against 1.096-1.107 s (+6.1 to +7.3%). The auditor's
own pairs read +3.9% to +5.6% for lex+parse: the same code moves 2-3% between builds (code
layout). Instructions are fixed: the lexer +6.8% over E3 (CP1's scalar scans +6.5, CP5 +0.3),
everything else back to E3's cost. So the lexing phase is over the 5% the owner accepted at
CP1 (recorded then as +5.6% wall for lexing, +4.4% for lex+parse); asked at E4 close, the
owner chose to fix the column computation now (below).

**Columns** (owner's choice at close; `perf` installed from here on: `perf stat -e
instructions:u,cycles:u`, and `perf record -e cycles:u` without `-g`, since call graphs are
refused at `perf_event_paranoid` 2). `advance_elm_col` decided per byte (13.18G
instructions, 14.7% of the corpus bench). A hand-counted column test first (bd3171d), then:

- Kept: two counts, the character starts other than `\r` (branch-free, vectorized) plus the
  `\r`s inside the overlapping ranges (acf2bfb). `perf stat` on `bench parse`: E3 74.98G
  instructions, lex 0.857 s, lex+parse 1.058 s; E4 before 79.35G, 0.920 s, 1.126 s; after
  77.95G, 0.893 s, 1.098 s. Lexing +4.2% and lex+parse +3.8% against E3 (load 1.3), inside
  the 5% accepted at CP1. IPC 2.86-2.87 throughout: the gap is instructions, not stalls.

`perf record` after: `Lexer::run` 21.5% of cycles, `Lexer::significant` 11.8%,
`advance_elm_col` 11.5% (now per-call cost: two calls per token on short spans, where the
vectorized count's setup dominates), `LocalInterner::intern` 9.1%, `inner_end` 7.6%,
`parse` 6.5%, `from_utf8` 5.0%. Stopped there (guard time-boxed, owner 2026-12-05).

Deferred to full pass (with the auditor's evidence):
- Columns per call: carry the column through the lexer's own scans instead of two
  `advance_elm_col` calls per token (11.5% of corpus cycles).
- Name interning: `LocalInterner::intern` 9.1% and `from_utf8` 5.0% (each name's bytes
  validated again, though the lexer already decoded them).
- `Syntax::token`/`tokens_into` always go through `bind` (whole node, a string compare per
  element): give token items precomputed sets as node Picks have; not hot in the profiles.
- The remaining accessor cost on clean s5-nest-8x (+0.8%) and the lexer's IPC (needs `perf`).

### E4 close gate
Long fuzz (frozen seeds copied to `target/e4-close/`): `lex_roundtrip` 1 h, 4,146,510 runs;
`parse_roundtrip_wellformed` 2 h, 201,650 runs; `analyze_no_panic` 10 min, 132,001 runs; no
crash. Oracle mutation fuzzing: 1,050 mutants, 50 per operator over all twenty-one (seeds
8001–8021, `negative check --spec target/e4-close/mutfuzz.toml`, `--jobs 1`), through Main: 0
mismatches, 0 internal errors; the oracle rejects 59.7% at Syntax. Suite, snapshot and negative
check ran green after the column fix (acf2bfb) and are not repeated.
