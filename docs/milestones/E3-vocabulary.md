# Milestone E3: vocabulary

## Goal
`nuni_base` and `nuni_ir` say what they are (architecture E3): one strongly-connected-components
function every graph walk shares, `nuni_ir` split by domain, spans and `extra` ranges as named
types, and the type builder's depth cuts under I5's one rule (a type deeper than 10,000 is a
`Limit`) instead of a silent poison type past 1,000 recursions. One output changes, as a stated
change re-recorded in a commit of its own: the `alias-arrows` workload (built to reach the cut).

## Scope
- Builds: `nuni_base::graph` (one Tarjan); `nuni_ir`'s files by domain; `nuni_base::ByteRange`
  for the HIR's `(u32, u32)` spans; `Range<T>` typed by element; the builder's cut as a `Limit`
  through its callers; the interface's alias nodes documented as kept on purpose.
- Not: inference's variables and scratch state, `nuni_types`' own cuts and the limit-order test
  (E6); canon's and inference's internal `at: (u32, u32)` parameters (E5, E6);
  recheck's `eq_in` (E7); the lexer's SIMD scans (E4, D4).

## Current state
- Two Tarjans: `nuni_canon::tarjan(n, &[Vec<usize>]) -> Vec<Vec<usize>>` (`crates/nuni_canon/
  src/lib.rs:660`; dependencies first; called at `lib.rs:616,637`, `decls.rs:108`, `expr.rs:700`;
  each caller recomputes self-loops from its edges) and `nuni_driver::imports::cycles(&[Vec<
  Target>], &[bool]) -> Vec<bool>` (`imports.rs:167`; members of a cycle, self-loops included,
  among reachable modules).
- `rng` (`nuni_base/src/rng.rs`, `SplitMix64`) is used by `Interner::with_seed`
  (`interner.rs:258`, the I12 test mode the driver's `interner_seed` selects), the driver's seeded
  merge order (`lib.rs`, `resolve`), and test and suite code.
- `nuni_ir/src/lib.rs` is 1,377 lines: HIR (`Range`, items, `ExprKind`, `PatKind`, `AnnKind`,
  declarations, `Hir`), types (`TyCon`, `Class`, `TypeNode`, `TypeView`, `TypeTable`,
  `alias_classes`, `Scheme`), the typed IR, interfaces (`IValue` .. `Interface`, `ModuleName`,
  `Import`) and `display_type*`; `builder.rs` and `elm_compat.rs` beside it.
- Spans in the HIR are raw `(u32, u32)`: `expr_span`, `pat_span`, `ann_span`, `locals`' spans
  (`lib.rs:536-546`) and five `name_span` fields. `Range { start, len }` into `Hir::extra`
  (`len` counts `u32`s, `push_extra`) carries no element type; readers wrap the `u32`s by hand,
  and five kinds hold pairs read with `chunks(2)` (`If`: condition, branch; `Case`: pattern,
  expression; `Record`,
  `Update`: field, expression; `AnnKind::Record`: field, annotation). `TypedIr::inst` holds an
  untyped `(ExprId, u32, u32)` range into `inst_args`.
- The builder cuts in two places, both silently to the poison type: `ann_in` (`builder.rs:116`,
  recursing on arrow spines and counting recursion past `MAX_DEPTH`, 1,000) and `copy`
  (`builder.rs:214`, an imported alias's body, with the importer's depth). Its memo of alias
  expansions (`expanded`, `builder.rs:59`) ignores depth, so a cut expansion is reused silently.
  Callers: canon (`decls.rs:534`, ports; `expr.rs:327`) and types (`lib.rs:225`, the interface:
  one builder for every constructor argument and alias body). Inference walks arrow spines
  iteratively and cuts at `MAX_TYPE_DEPTH`, 10,000, with `TYPE_DEPTH_LIMIT` (`nuni_types/src/
  infer/mod.rs:42`). `display_type_within` stops at depth 10,000 printing `…`.
- The snapshot's `adversarial/alias-arrows` (`nuni_suite/src/adversarial.rs:77-93`) is a `Lib`
  alias 1,001 arrows deep, expected to give `Main` an error type: E1 left it for E3 to change.
- Review-log note (E1 CP4): the builder's alias nodes reach only the interface (alias bodies,
  constructor arguments), never an importer's inference (`infer/import.rs` expands them).

## Design
### One SCC function
`nuni_base::graph::sccs<E: AsRef<[u32]>>(edges: &[E]) -> Sccs`: canon's iterative Tarjan,
moved, its visiting order kept exactly (roots in index order, successors in list order), so
every component and member order is today's; the per-`let` caller passes its lists uncopied
(the others convert theirs, off the hot path). `Sccs` is
flat (CSR, with the self-loop fact recorded during the walk): `iter()` over components
(`&[u32]`, dependencies first) and `cyclic(c)` (more than one member, or a self-loop). Canon's four call sites use it (and stop
recomputing self-loops), and `nuni_canon::tarjan` goes.
The driver's `imports::cycles` becomes a filter over it: its targets as successor lists, the
unreachable modules' lists emptied, then the members of cyclic components. The canon and
driver unit tests (order, self-loops, a 200,000-long chain without recursion) move to
`nuni_base` and keep their expectations.

### `rng` stays
`rng` stays in `nuni_base`, by the architecture's own exception: `Interner::with_seed` (the
I12 mode) needs it, and the interner is base vocabulary. The structural backlog line in
`docs/after-parity.md` is updated to say so.

### `nuni_ir` by domain
`lib.rs` keeps the crate comment, the index types and `pub use` of every item, so every public
path stays `nuni_ir::X`. The rest moves, unchanged, to `hir.rs`, `types.rs` (with `Scheme`),
`typed.rs`, `interface.rs` (with `Import` and `ModuleName`) and `display.rs`. The interface's
docs say its alias nodes are kept on purpose: the self-snapshot and recheck read them today, the
M7 alias-preserving metric will, and so will hover and `docs.json` (not written yet); an
importer's inference expands them (`infer/import.rs`). That closes the review-log note.

### Named spans and ranges
- `nuni_base::ByteRange { start: u32, end: u32 }` (byte offsets in one file, `in_file(file) ->
  Span`, `len()`) replaces every span `nuni_ir` stores as `(u32, u32)` (the six above) and the
  direct reads of them. `ctor_slots`' (union, tag) pairs are not spans and stay.
- `Range<T>` (start, len, `PhantomData<T>`; still 8 bytes, `Copy`) says what its elements are,
  and `len` keeps counting `u32`s (so `push_extra` and `as_usize` do not change). A single kind:
  `Range<ExprId>`, `Range<PatId>`, `Range<AnnId>`, `Range<LocalId>`, `Range<LetDefId>`, read with `Hir::ids(r) -> impl
  Iterator<Item = T>`; `Range<TypeId>` (`Scheme::quant`, `local_quant`) points into the quantifier
  pools and stays read through `quantifiers()`. The pair kinds: `Range<(ExprId, ExprId)>`,
  `Range<(PatId, ExprId)>`,
  `Range<(Symbol, ExprId)>`, `Range<(Symbol, AnnId)>`, interleaved as today, read with
  `Hir::pairs(r) -> impl Iterator<Item = (A, B)>`; no `chunks(2)` remains. `TypedIr::inst` becomes
  `(ExprId, Range<TypeId>)` (12 bytes, as now).

### The builder's cuts, under I5
- One bound: `MAX_TYPE_DEPTH` (10,000) moves to `nuni_base`, and inference, the builder, the
  display, recheck's bound and the harness's `elmbin` decoder share it. The builder walks arrow spines iteratively, as inference does, and both its
  cuts (`ann_in`, `copy`) bound the depth of the type they build, an `Alias` node counting one
  over its expansion and arguments, with inference's convention: a node at distance
  `MAX_TYPE_DEPTH` or more from the root is cut (as `freeze` and `import_type` do), so every alias
  body an interface holds imports without `import_type`'s silent cut. They check it twice against the same bound: on the way down
  (the depth of the position being built is a lower bound on the result's, so the recursion,
  about three frames per level, never passes 3 × 10,000 frames), and on the way up for what
  substitution and memo hits bring in (a type's depth is known from its children; the
  implementer keeps it per `TypeId`, in the builder or the table, by measurement).
- A cut yields the poison type and taints the builder: the memo keeps the taint with each
  expansion, so reusing a cut expansion taints again. The flag is sticky, so a builder reports
  exactly one `Limit`, `TYPE_DEPTH_LIMIT` with inference's message, at the first annotation that
  cut: the interface builder (one per module) in `Phase::Types` (dropped below `--through
  types`, as every diagnostic past `through` is; and only when inference reported no
  `TYPE_DEPTH_LIMIT` for the module, so the same type is not reported twice), canon's builders (one per port and per checked
  annotation; `annotation_too_short`'s signature changes to return the cut) in `Phase::Names`.
- A cut port reports the `Limit` only: `check_port` takes a type built by a builder that cut as
  fine, not as one that is not `Cmd` or `Sub` (other poison, such as a record extended by a
  non-record, still gives `BAD_PORT`); canon's annotation check (`annotation_too_short`, which maps the
  poison type to "not too short") surfaces the cut through its caller too.
- `TYPE_DEPTH_LIMIT`'s rows in the spec (`docs/spec/appendix-diagnostics.md`, the introduction)
  name the builder's cut beside inference's; the message stays inference's.
- `display_type_within`'s depth guard stays, as an output bound like its node cap (E3-D5):
  freezing reuses shared nodes, so a frozen type's longest path can pass 10,000 within I5's
  bound on the work, and the renderer cuts it to `…`.

## Data layout
`ByteRange` and `Range<T>` keep the 8-byte fields they replace; every HIR size assert stays.
`Sccs` is flat (CSR plus a per-component flag).

## Invariants & verification
- The self-snapshot clean at every checkpoint (gate profile); the mutant manifest matched;
  re-plants and plants reported; purity (E2) passes.
- `graph::sccs`: the moved tests, plus cases for the driver's filter (unreachable modules, a
  self-import), each able to fail.
- The builder's cuts, each by a test written before the change and failing on it. In the
  self-snapshot's workloads only `alias-arrows` changes: grown to 10,001 arrows, expecting `Lib`:
  `Limit`, `Types`, `TYPE_DEPTH_LIMIT` and `Main`: `Blocked` (`holds` takes the module). The rest
  go to `crates/nuni_driver/tests/limits.rs`: the boundary, `Lib`'s `A` 9,999 arrows (the deepest
  accepted) and `Main`'s `f : A` defined without parameters, so `A` is the root of `f`'s type:
  `Lib` accepted and no error type in `f` (`Expect::ErrorType`'s check moved there, inverted, for the
  silent-poison symptom); and `f : A` with a parameter, a Names `Limit` by design (canon's
  annotation builder counts `A`'s alias node, 10,000 deep); an alias chain declared top-down (so the memo cannot shorten it)
  past 10,000 deep; a rename chain of 100,000 aliases declared top-down (one `Limit`, no stack
  overflow: the cut on the way down); an imported alias expanded past the depth (`copy`); a
  1,001-arrow alias is accepted (it was cut before). A port whose type is cut gives exactly: one
  `Limit` in Names (canon's port builder), the interface's or inference's `Limit` in Types for the
  same type (inference's or the interface's, never both), and no `BAD_PORT`.
- Every plant or re-plant that stops applying is refreshed and run against its test again
  (CP3 and CP4 touch the files of several).
- The rename-chain test declares its 100,000 aliases without using them in an annotation:
  inference's own expansion of local aliases has no depth bound (a missing bound for E6, logged
  in `docs/review-log.md`).
- `nuni_ir`'s split: a pure move; the public API, checked by every dependent crate compiling
  unchanged at CP2.

## Performance workloads
None added. Canon's SCC runs per module and per `let` block, the driver's per check, now with
a CSR output and the `let` lists passed uncopied: at the close, `perf/ab.sh` with the milestone-E2 and HEAD
binaries on `perf/gen/letgen.py`'s, `mmgen.py`'s and `scalegen.py`'s workloads and the twelve
small ones of E2 CP2; a regression past the noise is a revert or an explanation.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| E3-D1 | `rng` stays in `nuni_base` | move it to `nuni_suite`; behind a test feature | the seeded interner (I12) is base code; a feature for one type adds a build mode | OPEN |
| E3-D2 | `sccs` takes `&[E: AsRef<[u32]>]` and keeps canon's visiting order | a successor closure; a new order | today's order fixes canon's definition order and so diagnostics; callers pass their lists without copying | OPEN |
| E3-D3 | `Range<T>` with a phantom element type | separate range types per element | one generic type, zero cost, and the reader's wrapping goes | OPEN |
| E3-D4 | The builder's cuts follow I5: the built type's depth past 10,000 (aliases counted), checked on the way down and up, arrow spines iterative, one sticky `Limit` per builder, poison kept | keep the 1,000 recursion cut as a second bound; check only the finished type; one `Limit` per annotation | one bound everywhere (I5); the old count was neither the result's depth nor I5's; checking only the finished type leaves the recursion unbounded (a stack overflow aborts past `catch_unwind`); the memo makes per-annotation counts order-dependent | OPEN |
| E3-D5 | `display_type_within`'s depth cut stays an output bound, not a `Limit` | a debug assertion; a `Limit` from rendering | rendering is output, not a type built; a shared frozen node can make a path longer than 10,000 legitimately, so an assertion would be false; the architecture's E3 line is about cuts that change a type (the builder's) | OPEN |

## Risks & mitigations
- **The SCC order changes.** It fixes canon's definition order, hence diagnostic order: the
  snapshot shows any change; keep the moved code's loop order exactly.
- **The cut's re-record.** `alias-arrows` changes by design (a `Limit` at 10,001 arrows, its old
  1,001 accepted): a stated change in its own commit, re-recorded under D21. Any other snapshot
  difference at CP4 is a bug unless it is a cut the new measure moved (cut at 1,000 recursions
  but under 10,000 deep, or the reverse), each named in that commit.
- **`Range<T>` spreads.** If one range's elements vary in type within it, it stays `Range<u32>`
  and Amendments says which.

## Checkpoints
1. **One SCC function.** `nuni_base::graph`; canon's four call sites and the driver's `cycles`
   on it; `nuni_canon::tarjan` removed; `tests/replant/M5-CP2-R1-B1.patch` refreshed if it
   stops applying. Accept: snapshot clean; the moved and new tests pass and can fail; no other
   Tarjan in `crates/` (`grep on_stack`).
2. **`nuni_ir` by domain.** The five files, as a pure move in a commit of its own; `lib.rs` under
   150 lines; then the alias docs and the backlog line for `rng`. Items move unchanged but for
   visibility (`pub(crate)` where a private
   helper, such as `quantifiers_in`, now crosses files). Accept: snapshot clean; no dependent
   crate changes; the move commit's `git diff --color-moved=zebra` shows no uncoloured line but
   `mod`, `use` and visibility lines.
3. **Named spans and ranges.** `ByteRange`, `Range<T>`, `Hir::ids`, `Hir::pairs`. Accept:
   snapshot clean; no span stored as `(u32, u32)` left in `nuni_ir` and no `chunks(2)` over
   `extra`; the size asserts unchanged.
4. **The builder's cuts.** The tests first, then the cuts. Accept: each test fails before and
   passes after; the snapshot differs only in `alias-arrows`, then is clean after its own
   re-record commit; the full gate green.

## Amendments
- CP1 (review): `Sccs` has no `Default` (its empty value has `starts: [0]`), and gains `cycles()`
  for the three callers that read only the cyclic components.
- CP2: the one test module split by file (the display test to `display.rs`, the two
  `alias_classes` tests to `types.rs`), so the move adds a second `mod tests` header and brace.
- CP3: canonicalization's and inference's span parameters (`names`, `report`, `expect`, …) take
  `ByteRange` too, so no reader converts back to a tuple; the syntax tree's `tokens.range` stays
  a tuple, converted once in canon's `token_bytes`. `Hir::at(r, i)` joins `ids` and `pairs`: a
  call's arguments are read by position in inference's call stack (no copy per call). `extra`
  is private (`Hir::new(module)` for canon's construction), so a range is the only way in.
- CP4: the port test asserts one Names `Limit` and no `BAD_PORT`, not a Types `Limit` too:
  inference converts an imported alias from depth 0 wherever it sits, so it never cuts that
  type (evidence: the test; logged for E6 in the review log). The memo keeps no taint: a
  builder's cut is sticky and every cut happens inside `ann`, which records the first, so a
  reused cut expansion changes nothing (a mutant dropping the taint passed every test).
  Four tests beyond the plan's list pin the cut on the way up (a substituted argument and a
  reused node, each in a local expansion and in an imported copy). Inference's depth message
  is one constant, `TYPE_DEPTH_MESSAGE`.
- Cleanup: `ByteRange` has no `len()` (nothing called it); `as_usize()` slices a file's text and
  `to(last)` joins two ranges, the two operations its readers use.

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES, DATA-LAYOUT): 14 blockers, 7 distinct, all fixed: the builder's cuts redesigned under I5 (result depth at the shared 10,000, arrow spines iterative, both cuts, a taint the memo keeps, one sticky `Limit` per builder with its phase named, no `BAD_PORT` cascade); `alias-arrows` a planned re-record, not a risk; pair ranges typed (`len` in `u32`s, `Hir::pairs`); the alias docs' readers corrected; the display guard kept as an output bound (a frozen type can be deeper); CP2's move check. Also: `sccs` over the callers' lists with a self-loop flag, `TypedIr::inst` typed, the sixth span, plants and the re-plant to refresh, the A/B's binaries and generators.
- Round 2: 13 fixes confirmed; 3 new blockers, fixed: the builder's depth convention made inference's (a 10,000-edge body would pass the builder and be cut silently by `import_type`), with a boundary workload and the no-error-type check kept; the port test's full expected list; measuring only the finished type left the builder's recursion unbounded (a long alias chain overflowing the stack), so the cut also checks on the way down, aliases counted, and a 100,000-alias chain test pins it. Also: `check_port` excuses only the builder's cut, canon's builders are per site, the re-record rule names moved cuts, the SCC input claim and the quantifier ranges corrected.
- Closing check (DRY-RUN): 3 blockers fixed: the boundary test's numbers (9,999 arrows, `f` without parameters; with one, a Names `Limit` by design); no double `Limit` (the interface builder reports only when inference did not); the tests' homes (only `alias-arrows` in the snapshot's workloads, the rest in `limits.rs`). Also: the missing range kinds, CP2's move as its own commit, refreshing every plant that stops applying, recheck's constant, inference's unbounded alias expansion logged for E6.
- blueprint final
