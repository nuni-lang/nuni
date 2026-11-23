# Review log

Findings from checkpoint reviews that were not fixed immediately, grouped by milestone and checkpoint.

## M1 — checkpoint 1 (workspace, nuni_base)
- **I12 coverage across files and well-known names (reviewer N2).** The seeded interner shuffles only within one merge; well-known names keep IDs 0..17 and earlier files' names stay below later files'. A Symbol-order leak between a user name and a well-known name, or across files, is invisible to the I12 diff. Fine for single-module M1. Before M3's cross-module I12: also permute merge order across files and offset well-known IDs in the seeded mode, or document why not.
- **Phase-2 interner overflow (reviewer N4).** `Interner::intern` `expect`s on u32 overflow of the session buffer (more than 4 GiB of distinct names). Phase 2 runs outside per-module `catch_unwind`, so this would abort the check rather than give `Limit`. Give phase 2 a fallible path when the driver gets its phase 2 (M3).

## M1 — checkpoint 4 (oracle runner)
- **Project input for the corpus (reviewer N3).** `read_project` hashes and copies every `.elm`/`.json` under the project directory (including `node_modules/`, `.git/`, `tests/`) and misses `source-directories` outside it (`"../shared"`). Fine for M1 fixtures; in M2 derive the oracle input from `elm.json` and its source directories.
