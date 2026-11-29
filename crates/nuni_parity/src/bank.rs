//! `nuni_parity bank <generator> <seed> <count>` (plan M5, Bank): writes programs `0..count`
//! of `seed` into `tests/bank/<generator>/<seed>-<n>/`, each judged by the oracle and nuni
//! first. A program the oracle cannot judge (it crashes, a limit, an internal error) or that a
//! corpus ledger rule touches is dropped; one where nuni and the oracle disagree is written and
//! reported (a nuni bug, which the frozen suite then fails on until it is fixed). `freeze`
//! then writes the oracle's answers into the written programs' headers.

use std::path::Path;

use nuni_suite::bank::Generator;
use nuni_suite::runner::CHECKED_THROUGH;

use crate::oracle::Oracle;

/// What [`make`] did.
#[derive(Debug, Default)]
pub struct Made {
    /// Programs written.
    pub written: usize,
    /// Programs already in the bank, left as they are.
    pub kept: usize,
    /// Programs dropped, with why.
    pub dropped: Vec<String>,
    /// Programs written on which nuni and the oracle disagree, with the disagreement.
    pub mismatches: Vec<String>,
}

/// Makes programs `0..count` of `seed` with `generator` into `repo/tests/bank`.
pub fn make(
    oracle: &Oracle,
    repo: &Path,
    generator: Generator,
    seed: u64,
    count: u64,
) -> Result<Made, String> {
    let ledger = crate::ledger::load(repo)?;
    let bank = repo.join("tests/bank").join(generator.name());
    // A run killed while staging leaves only its hidden staging directory: cleared here.
    for e in std::fs::read_dir(&bank).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && name.contains(".stage-") && e.path().is_dir() {
            std::fs::remove_dir_all(e.path())
                .map_err(|err| format!("{}: {err}", e.path().display()))?;
        }
    }
    let mut made = Made::default();
    for n in 0..count {
        let id = format!("{seed}-{n}");
        let target = bank.join(&id);
        if target.exists() {
            made.kept += 1;
            continue;
        }
        let program = generator.program(seed, n);
        // Judged where the oracle builds it, outside the repository, in a directory named by
        // the program's contents (nothing under the cache is deleted, so a stale module of an
        // older program cannot be judged with this one).
        let mut h = nuni_base::hash::Fnv1a::default();
        for (path, text) in &program.modules {
            for part in [path.as_bytes(), text.as_bytes()] {
                h.write(part);
                h.write(&[0]);
            }
        }
        let hash = h.finish();
        let project =
            oracle.root.join("bank").join(generator.name()).join(format!("{id}-{hash:016x}"));
        program.write(&project).map_err(|e| format!("{}: {e}", project.display()))?;
        let mut report =
            crate::run::run_project(oracle, &project, CHECKED_THROUGH, &Default::default())
                .map_err(|e| format!("{id}: {e}"))?;
        crate::ledger::apply_corpus_rules(&ledger, &mut report);
        let why = report
            .not_comparable
            .first()
            .or(report.internal.first())
            .or(report.ledger_fired.first());
        if let Some(why) = why {
            made.dropped.push(format!("{}/{id}: {why}", generator.name()));
            continue;
        }
        made.mismatches
            .extend(report.mismatches.iter().map(|m| format!("{}/{id}: {m}", generator.name())));
        // Published whole or not at all: an existing directory is a finished program.
        crate::oracle::stage_then_publish(&target, |d| {
            program.write(d).map_err(|e| format!("{}: {e}", d.display()))
        })?;
        made.written += 1;
    }
    Ok(made)
}
