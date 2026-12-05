# Milestone E4: syntax

## Goal
The CST has one declared shape and `nuni_syntax` reads like its grammar (architecture E4): every
node kind's own tokens and child slots are declared in one table, accessors and one generic walk
are written against it, a test and a debug assertion hold the parser to it, the syntax crate's
diagnostic wording lives in one `messages` module, the lexer keeps one set of scans (the scalar
ones; D4 superseded), and the lexer and parser are reworked line by line. No output changes: the
CST is declared as built (no kind, slot or nesting changes; reshaping waits for the formatter),
so the self-snapshot stays clean at every checkpoint and the mutant manifest matches.

## Scope
- Builds: `nuni_syntax::shape` (the table, the matcher, `conforms`); slot accessors on the views;
  `SyntaxTree::walk`; `nuni_syntax::messages`; the scalar-only lexer; the whole-tree consumers
  (`mutate`, `dump cst` and through it the snapshot recorder, the harness's tree walks, the syntax
  tests) on the walk.
- Not: canonicalization's and the driver's raw `children()` and kind dispatch (E5, which then
  makes `SyntaxTree::children` crate-private); a faster lexer (D4: a later redesign measured
  against this one); any change to kinds, slots, nesting or the parser's recovery.

## Current state
- `cst.rs` (328 lines): `Node` is 16 bytes (`kind: SyntaxKind` as `u16`, `flags`, `first_token`,
  `end_token`, `subtree_size`; asserted), in postorder with the root last; a subtree is
  `[id + 1 - subtree_size, id]`. Tokens are not nodes: a node's own tokens are those of its range
  in no child (`cst.rs:28`). 63 kinds (`cst.rs:33-166`); `is_pattern` is a range check on
  declaration order. Traversal: `SyntaxTree::children(id) -> Vec` (allocating), and in `ast.rs`
  `Syntax::children_rev` (non-allocating, last first), `children_into`, `children_where`,
  `child_of(kind)`, `last_child`. `SyntaxTree::verify` checks I3 (order, disjointness,
  containment, `Eof` last). No own-token helper in syntax; canon has one (`nuni_canon/src/
  lib.rs:179`).
- `ast.rs` (381 lines): a `views!` macro makes 63 views (`cast`, `syntax`); about 17 hand-written
  accessors, by kind search or position from the end; most kinds (`ECase`, `ELet`, `EIf`,
  `ERecord`, …) have none.
- Parser (`parse/*`, 1,898 lines): mark/finish builder; `missing()` an empty `Missing`;
  `skip_to_boundary` wraps the rest of an item in `Error`, a sibling of the item under `File`;
  `end_item` sets `ERRORED` on top-level items. Recovery inside an item: `expect` pushes a
  `Missing` node where a token was required (`mod.rs:297-305`) and parsing often goes on; some
  paths skip a required token with nothing in its place (type, port and infix names, a lambda's
  pattern, a field name); `EOperatorRef` swallows tokens up to `)`; `PLiteral` takes a `Float`;
  `value_decl` puts an `Error` between an `Annotation` and the definition; the depth limit puts
  `Missing` in expression, pattern and type positions. Every `missing()` follows `error()` or the
  depth limit, both of which mark the item errored. Separators (`,`, `|`) are the parent's own
  tokens between children; `EIf` is flat over `else if`. The depth counter stops at 512 levels,
  but each level may add wrapper nodes and `limit_depth` keeps deeper trees (with a `Limit`).
  Messages: 48 `error(` and 25 `expect(tok, "what")` call sites (`format!("expected {what}")`),
  six literals in `check_effects`' table reaching `Diagnostic::error`, the nesting `Limit` text
  `format!`ed twice; the lexer: 13 literal `diag` calls, eight literals passed to `number`'s
  `bad` closure (`lex/mod.rs:929-1009`), and `NOT_UTF8`.
- Lexer (`lex/mod.rs` 1,214, `lex/simd.rs` 105): `trait Scan` (five static scans) with `Scalar`
  and `simd::Simd`; `lex` is SIMD, `lex_scalar` scalar, both public. `portable_simd` is the only
  `#![feature]` in `crates/*/src` (`lib.rs:10`). Only `Simd::block` reads past `len`: the 64-byte
  zero padding (`SourceText::new`, `PADDING`, `padded()`) has no other reader. I4 checks:
  `fuzz_targets/lex_simd_vs_scalar.rs`, `tests/invariants.rs:20`, `nuni_parity/tests/
  corpus_lex.rs:42-49,165`, `simd.rs`' unit test, through `Lexed::same_as`.
- Whole-tree consumers: `dump::cst` (recursive over `children`; used by `nuni dump cst` and by
  the snapshot recorder's digest), `nuni_suite/src/mutate.rs` (`nodes_of` iterates `tree.nodes`
  in index order; one positional `children(b)[0]`), `nuni_parity` (`corpus/mod.rs:1358,1365`,
  `oracle.rs:133`, `tests/recovery_locality.rs`, `tests/locality/mod.rs`, `tests/corpus_lex.rs`),
  the syntax tests (`views.rs`, `cst_shapes.rs`, `invariants.rs`). The printer is a token
  concatenation (`SyntaxTree::print`).
- The mutant manifest (`parity/mutants.toml`): one SHA-256 per mutant
  (`<operator>-<seed>-<index>`); `negative check` stops on any difference; the generator picks
  from `nodes_of` lists with SplitMix64, so its node order is pinned.
- `tests/cst_shapes.rs` pins the node-kind trees of ten constructs (no tokens, no recovery).

## Design

### The shape table
- `nuni_syntax::shape` declares, per `SyntaxKind`, its shape: a regular sequence of items in
  source order. An item is an own token (a set of `TokenKind`s) or a child node (a set of
  `SyntaxKind`s); items group, and a group or an item is required, optional or repeated, so
  separated lists (`'[' (e (',' e)*)? ']'`) and the flat `if` chain (`('if' e 'then' e 'else')+ e`)
  are written as built. Doc comments are declared where they attach (an optional leading item of
  the declaration kinds, and `ModuleHeader`'s optional last item); other trivia are not items. Items are named where an accessor reads
  them. How the table is written (a declarative macro or plain data) is the implementer's, as
  long as it is the one source the accessors, the matcher and the spec's grammar paragraphs
  (`docs/spec/03-grammar.md`'s "Node kinds", `cst.rs:28-30`, which then point to it) agree with.
- The table is the clean grammar, and it is deterministic read from the right: at each step the
  next item to the left decides which item or group it belongs to (LL(1) mirrored), with one
  allowance: a repeated group with required items to its left (`ECall`'s `callee arg+`) is
  bounded by counting the node's children first. A unit test checks every kind. Matching runs
  right to left because only that direction steps in O(1) on the postorder array
  (`children_rev`, own tokens between children): conformance is linear in nodes plus tokens and
  an accessor is O(arity) with no allocation.
- Clean nodes match their shape exactly, strictly from the right. A node the strict match
  rejects (only a recovered one: the parser truncates on the right, stopping early) is matched
  again left to right, anchored at its start, over one reused scratch buffer of its items
  (allocated on that path only): there the matcher is lenient in exactly these ways, the
  parser's recovery mechanisms: a `Missing` node stands for one item; a required item or group
  may be absent; matching may stop at any item. A `Missing` never extends a repetition already
  begun: it fills the next required node item if one comes before the next present element,
  else the next token item (so `f x` with no `=`, `\x` with no `->` and a branch with no `->`
  bind their `Missing` as the body, as `body()` reads it today). Error-only extras are
  declared per kind and accepted only there: `ValueDecl` takes an `Error` after its
  `Annotation`, `Error` may hold an `Error`, `EOperatorRef` may own any tokens, `PLiteral` a
  `Float`. "Inside an errored item" includes the flagged item node itself. `File`, the root, is
  never flagged: its clean shape is `Error* (ModuleHeader Error*)? (Import Error*)*
  (InfixDecl Error*)* (decl | Error)* Eof`, with the condition that every top-level `Error`
  carries `ERRORED`. Outside errored items no `Missing` or `Error` node exists at all (checked;
  it holds today), and a node outside an errored item that only the lenient match accepts does
  not conform. If a clean tree
  does not fit the grammar, the table declares it as built (E4 changes no tree) and Amendments
  names the kind.
- `shape::conforms(&SyntaxTree) -> Result<(), String>` checks every node and names the first that
  does not conform (kind, token range, the item it stopped at). `parse` debug-asserts it on the
  tree it returns, so the gate profile checks it on every set the gate parses (conformance,
  bank, corpus, stripped, negative, mutants); `parse_roundtrip_wellformed` calls it explicitly.

### Accessors and the walk
- Every named item has an accessor on its view. A single one returns `Option<_>` of its view
  when the item has one kind, a `Syntax` when it may be several (a body), or a token index; a
  repeated one returns a non-allocating iterator (last first, as `children_rev`) or fills a
  caller's `Vec` in source order. Accessors find their item with the kind's matcher, O(arity),
  never by kind search or position, with the same strict-then-left-anchored rule as
  conformance (so they need no `ERRORED` flag). An accessor runs the whole strict match before
  trusting a binding, so even an end-anchored one (`body`, `tipe`, `inner`) costs O(arity plus
  own tokens), linear per node: stopping early on the right would bring back the truncation
  binding bug. The existing accessors keep their names,
  signatures and results, recovered trees included; where the item rule would answer otherwise
  (`ValueDecl::name_token` and `body` over `[Annotation, Error, …]`), the accessor keeps today's
  rule and Amendments names it. `child_of`, `children_where` and the positional helpers stay
  only while a caller outside syntax needs them (E5 removes the rest, and checks its
  errored-item reads against the snapshot).
- `SyntaxTree::walk(&self) -> Walk` (and `Syntax::walk` for a subtree) yields, in source order,
  `Enter(NodeId)`, `Token(u32)` for each of the node's own tokens and trivia, and
  `Exit(NodeId)`. An empty node (a `Missing`, or an `Exposing` or `EffectManager` finished
  around one) comes before a token at the same position. Its
  state is one growable stack of pending children, reused: amortised, nothing allocated per node,
  O(depth plus the open siblings along the path), whatever the depth the parser built. Its token
  events cover every token exactly once, in order, so concatenating them is `print` (I2
  restated, tested).
- Whole-tree consumers move onto the walk: `dump::cst`, the syntax tests (`cst_shapes.rs`'
  helper, `views.rs`, `invariants.rs`) and `mutate`. The harness's semantic reads move onto
  accessors (`nuni_parity/src/corpus/mod.rs:1358,1365`, `tests/corpus_lex.rs`,
  `tests/recovery_locality.rs`, `tests/locality/mod.rs`), so E5 can make `children` private. `mutate`'s picks
  keep their order (each `nodes_of` list in node-index order, as today): the manifest proves it.

### Messages
- `nuni_syntax::messages` owns the wording of every lexical and syntax diagnostic: one function
  or constant per message (with its arguments), named for the problem; the lexer and parser call
  it and build no message text themselves. `expect` takes a `messages` item, not a `what`
  string; `bad`, `check_effects`' table and the nesting `Limit` go through it too. The move is
  scripted, each edit asserting its match (Lessons M1, E1), and a one-off check before the
  commit finds every pre-CP2 message literal byte-identical in `messages.rs` (the snapshot only
  sees messages some input triggers).

### One set of scans
- `simd.rs`, the `Scan` trait and its type parameter, `lex_scalar`, `Lexed::same_as` (if no
  other user), I4, `lex_simd_vs_scalar` and every SIMD-against-scalar comparison go; `lex` is the
  scalar lexer; `portable_simd` is no longer enabled. The padding goes too (nothing else reads
  past `len`): `SourceText` keeps its 4 GiB refusal; `padded()`, `PADDING` and the "a zero is
  a possible end" doc go, and the lexer's own rule (a NUL inside a comment or string is
  content) stays documented where the docs are rewritten. If a scan turns out to rely on a readable byte at `len`, the padding
  shrinks to what it needs and Amendments says why.
- Before `simd.rs` goes, unit tests pin each of the five scans' stop sets (I1 checks tiling
  only: a scan stopping a byte early inside a string still tiles).
- Updated in the same commit: the architecture's I4 row, fuzz-budget row and E4 notes, and every
  line describing the padding or the SIMD lexer (`architecture.md:42,110-111,196-198,216-218`),
  the crate's docs (`lib.rs`, `lex/mod.rs:453-456`); D4 already records the decision.

### Line by line
- Every function of the lexer and the parser is read and reworked for the elegance standard:
  names, structure, comments that say why, no duplicated logic, recovery written once. Behaviour
  is frozen: the snapshot (CST digests, diagnostics with their places and messages) stays clean
  and the mutant manifest matches. Changes are listed per file in the cleanup log.

## Data layout
`Node` is unchanged (16 bytes, asserted), and no side array is added. The table is static: per
kind, its items and groups; an item is a name, a token-or-node set (a bit set over `TokenKind`
or `SyntaxKind`) and a repetition. The walk's state is one growable stack.

## Invariants & verification
- Shape conformance (architecture Verification, E4): `parse`'s debug assertion on every gate set;
  a `nuni_suite` test running `conforms` over conformance, the bank and the frozen fuzz corpus
  in release; `parse_roundtrip_wellformed` calls it. Each can fail: planted changes turn the
  test and the fuzz target red, checked once per plant: a parser that silently accepts a token
  kind the table does not list in a clean item (a `QualLower` taken as a `PVar`, no error), a
  table that drops a kind the parser still emits, and a parser that emits a child in the wrong
  item. (Narrowing the parser cannot fail conformance: the input goes to the error path.)
- The table's right-to-left determinism test (every kind); every `SyntaxKind` has a shape; no
  `Missing` or `Error` node outside an `ERRORED` item.
- The walk: token events concatenate to `print` on the bank and conformance; `Enter`/`Exit`
  nest; nodes come in source order (each `Enter`'s first token not before the previous one's);
  run on the nesting-past-the-limit workload and `s5-case`.
- Accessors: `views.rs` extended to one test per construct that reads every item of a parsed
  example, including a recovered one; every existing accessor returns today's result on
  recovered trees (the `ValueDecl [Annotation, Error]` body and name, `f x` with no `=`, `\x`
  with no `->`, a case branch with no `->`).
- The self-snapshot clean at every checkpoint (gate profile); the mutant manifest matched;
  plants and re-plants refreshed when a patch stops applying and reported again; purity passes.
- I4 and its target removed with D4; `invariants.rs` keeps I1, I2, I3, I5 and the lexer rules.

## Performance workloads
- The lexer without SIMD: `perf/ab.sh` milestone-E3 against HEAD on W1 (typical, 1,000 and
  8,000), W2 (long line), the S5 shapes and `nuni_parity bench`. D4 recorded a 3% gain for the
  scans; a loss up to 5% on a lexing-heavy workload is the accepted price (owner, "only one
  should survive"); more than that is investigated before the commit lands.
- Conformance and the walk are linear (scaling.sh over W3 and S5 shapes at 2x, 4x, 8x); the
  debug assertion costs only debug and gate builds.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| E4-D1 | Shapes as regular sequences with groups, matched strictly right to left over own tokens and children, deterministic from the right; a rejected (recovered) node re-matched leniently left to right from a reused buffer | left to right (a source-order step costs a subtree scan or a buffer); a first-child/next-sibling side array (4–8 bytes a node); stored slot indices | `Node` stays 16 bytes and the tree as built; right to left steps in O(1), so accessors are O(arity) without allocating and conformance is linear | OPEN |
| E4-D2 | One clean grammar; inside `ERRORED` items a lenient mode built from the parser's mechanisms (`Missing` for any item, absent items, early stop) plus declared error-only extras; no `Missing`/`Error` outside errored items | recovery shapes in the clean table; prefix-plus-`Error` only; no check inside errored items | the clean table stays strict, so a parser bug in clean code is caught; the lenient mode still checks order and kinds in recovery trees, which the snapshot pins | OPEN |
| E4-D3 | Conformance as a debug assertion in `parse` plus explicit release checks | a check in `verify` only; a test only | the gate profile then checks every tree it parses at no release cost; the fuzz target and a suite test cover release | OPEN |
| E4-D4 | The padding goes with the SIMD scans | keep it for a future fast lexer | nothing reads past `len`; a future redesign brings what it needs | OPEN |

## Risks & mitigations
- **A tree the table cannot express.** CP3 declares every kind and runs `conforms` over the gate
  sets before writing accessors (its own spike). A clean tree that does not fit is declared as
  built; an errored one that escapes the lenient mode gets a declared extra. If more than five
  kinds need extras beyond those listed, stop and record the shapes for the formatter's
  reshaping.
- **`mutate`'s order drifts.** The manifest fails on any byte; keep `nodes_of`'s index order.
- **Lexing slows past 5%.** Profile the scalar scans on W2 before landing; a scalar improvement
  is allowed (measured), a second scan set is not.
- **Accessors slow canonicalization.** The existing accessors (on `check`'s path through canon)
  are re-expressed on the matcher: CP4's acceptance includes an A/B through `check` on
  `s5-line` (one call of 625,000 arguments, `ECall::parts_into`), `s5-case`, `s5-record` and W1.

## Checkpoints
1. **One set of scans.** The stop-set tests first; then remove the SIMD scans, the generic,
   `lex_scalar`, I4, the target, `portable_simd` and the padding, and update the docs listed.
   Accept: snapshot clean; no `portable_simd`, `Scan` or `lex_scalar` in `crates/` or `fuzz/`;
   the lexer A/B within the risk rule; `lex_roundtrip` fuzz 60 s.
2. **Messages.** `nuni_syntax::messages`; every lexical and syntax message through it. Accept:
   snapshot clean; every message argument in `lex/` and `parse/` is a `messages` item (no
   string literal or `format!` reaches `diag`, `bad`, `error`, `expect` or a `Diagnostic`
   constructor there); the one-off literal check passes.
3. **The shape table and conformance.** Every kind declared, `conforms` run over the gate sets
   first; then the debug assertion, the suite test, the fuzz target's call, the spec paragraphs
   pointed at the table. Accept: conformance holds on every gate set; each planted shape change
   (clean and errored) is caught; the determinism, coverage and no-`Missing`-outside tests pass.
4. **Accessors and the walk.** Item accessors, `walk`, the whole-tree consumers moved. Accept:
   snapshot clean; mutant manifest matched; the walk's tests; no `children(` call left in
   `dump.rs`, `mutate.rs`, the harness files named above or the syntax tests; the A/B through
   `check` on `s5-line`, `s5-case`, `s5-record` and W1 within noise.
5. **The lexer, line by line.** Accept: snapshot clean; every function listed as read in the
   cleanup log with its change or "kept"; `lex_roundtrip` fuzz 60 s.
6. **The parser, line by line.** Accept: snapshot clean; mutant manifest matched; each file's
   functions listed as in CP5; `parse_roundtrip_wellformed` fuzz 60 s.

## Amendments
- CP3 (review round 1): the error-only extras are recovery items written in the table at their
  place (`Item::recovery`), not per-kind sets accepted anywhere: the strict automaton omits
  them, the lenient one matches them where written (`ValueDecl`'s `Error` right after the
  annotation, `EOperatorRef`'s tokens before `)`, `PLiteral`'s `Float`, `Error`'s `Error`).
  Same four extras; a recovery bug that puts one elsewhere is now caught.
- CP4: a single accessor whose item may be of several kinds returns `Option<NodeId>`, not a
  `Syntax`: the existing ones (`body`, `tipe`, `inner`) keep that signature, and the new ones
  follow it so a view's accessors read alike. Repeated items fill a caller's `Vec`
  (`*_into`); `Module::items_rev` stays the one iterator.
- CP4: `ValueDecl::name_token` keeps its token rule (the first significant token after the
  annotation, if it repeats the name), and `ValueDecl::body` falls back to the recovery item
  `skipped` (the `Error` after a broken annotation): both are today's answers on
  `[Annotation, Error, …]`, kept until E5 reads recovered definitions.
- CP4 (review B1): four existing accessors answer by the binding rule, not today's child
  rule, inside errored items: `ELambda::params_into`/`body` (`\` alone: its `Missing` is
  the required parameter, not the body), `EParen::inner` and `TParen::inner` (an unclosed
  paren's inner is what it holds, or the first `Missing`, not the trailing one for `)`).
  Measured over conformance, the bank and the frozen fuzz copy: these four differ, and only
  inside errored items, which nothing reads today (canonicalization skips them); every other
  existing accessor gives today's answer everywhere. The new answers are the rule's, and the
  better ones for the parens; `recovered_nodes_answer_by_the_binding_rule` pins them.
- CP4 (performance): node accessors do not always run the match. On a node outside errored
  items, an item whose node kinds no other node item of its shape takes is found by child
  kind alone (`shape::nodes`; the old scan's cost), checked against `bind` on every call in
  debug builds. Whether a node is inside an errored item is its own flag, `Node::IN_ERRORED`,
  set by `parse` on every node of such an item: the driver moves `tree.diagnostics` out, so
  the plan's "no ERRORED flag needed" holds for the binding, not for this shortcut. Without
  it W1 read +8.7% through `main` (perf log, E4 CP4). (At CP4 the flag was one bit on the
  root; the E4 guard made it per node, since one broken declaration sent every accessor in the
  file down the validating path: s5-nest-8x with one +45% instructions against E3.)

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES): 12 blockers, 5 distinct, all fixed: shapes as regular sequences with groups (separated lists, the flat `if` chain); recovery from the parser's own mechanisms as a lenient mode inside errored items with declared extras, the clean table strict and no `Missing`/`Error` outside errored items; matching right to left (the only O(1) direction on the postorder array), the walk on a growable stack (the 512 bound was the counter's, not the tree's); the full message inventory and an acceptance that every argument is a `messages` item; counts corrected (63 kinds). Also: the stop-set tests before SIMD goes, every padding/SIMD doc line, doc comments declared, accessor return types, the canon A/B at CP4, CP3 as its own spike.
- Round 2: every round-1 fix confirmed; 1 new blocker, fixed: lenient matching from the right bound a truncated node's children to the wrong items, so a node the strict right-to-left match rejects is re-matched left-anchored from a reused buffer (recovered nodes only), and accessors use the same rule. Also: existing accessors keep today's results and signatures on recovered trees (tested), `ModuleHeader`'s trailing doc comment, `s5-line` in the A/B.
- Closing check (DRY-RUN): 3 blockers fixed: `File` (never flagged) declares top-level `Error`s in its clean shape, each required to carry `ERRORED`; one rule for where a `Missing` binds (never extending a begun repetition; the next required node item first); the plants widen the parser or narrow the table (a narrowed parser goes to its error path and conforms). Also: the harness's reads onto accessors, empty nodes before tokens, the padding's doc, the accessors' linear cost stated.
- blueprint final
