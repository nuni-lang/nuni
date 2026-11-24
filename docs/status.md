# Status — 2026-11-24
Milestone: 4 types and the typed IR       Phase: plan (review round 1 applied)
Done: M1–M3 tagged and pushed; M4 plan drafted, round-1 critics' 9 blockers fixed (209 lines)
Now: stopped for a machine reset; nothing running, worktree clean, everything pushed
Waiting on user: nothing
Open items: M4 plan review round 2 (re-ask the 4 lenses on the fixes) and the closing DRY-RUN
Next: finish the M4 plan review, append "blueprint final", commit `plan: milestone 4`, then CP1
After a reset: restore ~/.cache/nuni (oracle results, corpus) and fuzz/corpus from backup, or
  rebuild: `cargo build --release`, then `nuni_parity corpus fetch` and `corpus build --jobs 1`
  (hours; the snapshot is pinned in parity/corpus.toml); workloads per perf/README.md
