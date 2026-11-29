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
    let mut made = Made::default();
    for n in 0..count {
        let id = format!("{seed}-{n}");
        let target = bank.join(&id);
        if target.exists() {
            made.kept += 1;
            continue;
        }
        let program = generator.program(seed, n);
        // Judged where the oracle builds it, outside the repository (rewritten in place: a
        // program is a function of its id, and nothing under the cache is deleted).
        let project = oracle.root.join("bank").join(generator.name()).join(&id);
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
        program.write(&target).map_err(|e| format!("{}: {e}", target.display()))?;
        made.written += 1;
    }
    Ok(made)
}
