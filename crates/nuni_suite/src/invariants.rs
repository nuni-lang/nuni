//! The invariant checks that need no oracle (architecture D20): I7, the typed IR rechecked by
//! the small trusted checker, and I8/I12, results independent of the thread count and of
//! symbol numbering. The suite runs them on conformance and the bank; the parity harness on
//! the corpus.

use nuni_base::Phase;
use nuni_driver::{Options, Project, ProjectResult, Verdict};

/// I7 on a checked project (`Retain::TypedIr`, through `through`): every analyzed module is
/// rechecked, which must not panic; an accepted one free of Types errors must pass, and the
/// root package's, when inferred, must be free of poison. (A dependency's Types errors do not
/// reject it, since Elm built it, and its typed IR is then partly poison; a module importing
/// such a dependency can get poison from it, so only the root's poison is judged.)
pub fn recheck(project: &Project, result: &ProjectResult, through: Phase) -> Rechecked {
    let mut out = Rechecked::default();
    for m in &result.modules {
        let Some(t) = &m.typed else { continue };
        let outcome = nuni_recheck::recheck(t, &result.interfaces);
        let type_errors = m.diagnostics.iter().any(|d| d.phase == Phase::Types);
        if m.verdict != Verdict::Accept || type_errors {
            continue;
        }
        out.modules += 1;
        out.root_modules += usize::from(m.package == project.root);
        out.typed_exprs += t
            .expr_type
            .iter()
            .filter(|&&ty| !matches!(t.types.view(ty), nuni_ir::TypeView::Error))
            .count();
        let name = &project.packages[m.package].name;
        if m.package == project.root
            && through >= Phase::Types
            && let Err(e) = nuni_recheck::poison_free(t)
        {
            out.problems.push(format!("recheck {name} {}: accepted, but {}", m.name, e.message));
        }
        if let Err(errors) = outcome {
            out.problems.push(format!(
                "recheck {name} {}: {} inconsistencies, first: {}",
                m.name,
                errors.len(),
                errors[0].message
            ));
        }
    }
    out
}

/// What [`recheck`] found.
#[derive(Debug, Default)]
pub struct Rechecked {
    /// Accepted modules rechecked.
    pub modules: usize,
    /// Of those, the root package's.
    pub root_modules: usize,
    /// Their expressions with a real (non-poison) type: shows the rules had something to check.
    pub typed_exprs: usize,
    /// One line per failure.
    pub problems: Vec<String>,
}

/// I8 and I12's configurations: 1 and 24 threads, and four interner seeds (each permutes the
/// merge order, so a difference between two modules' symbol order shows when one swaps them).
pub fn configurations() -> [Options; 6] {
    let base = Options::default();
    [
        Options { threads: 1, ..base.clone() },
        Options { threads: 24, ..base.clone() },
        Options { threads: 4, interner_seed: Some(7), ..base.clone() },
        Options { threads: 1, interner_seed: Some(8), ..base.clone() },
        Options { threads: 2, interner_seed: Some(9), ..base.clone() },
        Options { threads: 1, interner_seed: Some(10), ..base },
    ]
}

/// I8 and I12 on a project: its self-snapshot entries (everything nuni outputs) under every
/// [`configurations`] are the first's. `Err` describes the first difference.
pub fn deterministic(project: &Project) -> Result<(), String> {
    let [first, rest @ ..] = configurations();
    let want = crate::snapshot::record(project, &first)?;
    for (k, options) in rest.into_iter().enumerate() {
        let got = crate::snapshot::record(project, &options)?;
        if got != want {
            let at = want.iter().zip(&got).find(|(a, b)| a != b);
            return Err(match at {
                Some((a, b)) => format!("configuration {}: {a:?} against {b:?}", k + 1),
                None => {
                    format!("configuration {}: {} entries against {}", k + 1, want.len(), got.len())
                }
            });
        }
    }
    Ok(())
}
