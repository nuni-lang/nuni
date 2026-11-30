//! The per-module policy (architecture: Interfaces, `nuni_driver`): what decides a module's
//! verdict and whether, and how, it is analyzed. Phase 2 and phase 3 apply it to a project's
//! modules as their facts and imports' verdicts come in; [`crate::Session`] to one module
//! whose imports' verdicts are known up front. The rules live only here, so the two cannot
//! drift (the purity test checks they agree).

use nuni_base::{DiagKind, Diagnostic, Phase};

use crate::{Verdict, verdict};

/// What phase 2 learns about a module before any analysis.
pub(crate) struct Facts {
    /// Its parse panicked.
    pub panicked: bool,
    /// A dependency's module of the same name shadows it.
    pub shadowed: bool,
    /// No syntax errors.
    pub ok: bool,
    /// Its header and imports parsed.
    pub analyzable: bool,
    /// A member of an import cycle.
    pub in_cycle: bool,
    /// An import failed to resolve.
    pub import_problem: bool,
    /// The last phase it is checked through.
    pub through: Phase,
}

/// A module's decision from its own facts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Decision {
    /// Its verdict, with no analysis.
    Done(Verdict),
    /// `Reject(Syntax)`, analyzed for its other declarations' diagnostics: `recover` when its
    /// header and imports parsed and resolved, so it is analyzed with its imports once they
    /// all finish `Accept` (plan M5, recovery); otherwise against no imports.
    Broken { recover: bool },
    /// Its verdict waits for its imports: `Blocked` unless they all finish `Accept`, and then
    /// its analysis.
    Waits,
}

/// How a module is analyzed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Analysis {
    /// Its verdict comes from the analysis.
    Counted,
    /// A recovering syntax-broken module, with its imports: diagnostics only.
    Recovering,
    /// Any other syntax-broken module, against no imports: limits and internal errors only.
    Alone,
}

/// The decision, by the architecture plan's precedence: a panic, then shadowing, then the
/// module's own syntax errors, then the import graph (cycles before import errors). Through
/// Syntax the graph decides nothing.
pub(crate) fn decide(f: &Facts) -> Decision {
    let graph = f.through >= Phase::Imports;
    if f.panicked {
        Decision::Done(Verdict::Internal)
    } else if f.shadowed {
        // Elm never reads a shadowed module (`Build.hs:276-278`).
        Decision::Done(if graph { Verdict::Blocked } else { Verdict::Accept })
    } else if !f.ok {
        Decision::Broken { recover: f.analyzable && graph && !f.import_problem }
    } else if graph && f.in_cycle {
        // Elm looks for cycles before checking any module (`Build.hs:574-585`), so a cycle
        // member is a project error even when it also has import errors.
        Decision::Done(Verdict::ProjectError)
    } else if graph && f.import_problem {
        Decision::Done(Verdict::Reject(Phase::Imports))
    } else {
        Decision::Waits
    }
}

/// The verdict a module's own facts give, before its imports finish (`None` for one that
/// waits for them).
pub(crate) fn own_verdict(d: Decision) -> Option<Verdict> {
    match d {
        Decision::Done(v) => Some(v),
        Decision::Broken { .. } => Some(Verdict::Reject(Phase::Syntax)),
        Decision::Waits => None,
    }
}

/// Whether what happens to a module depends on its imports' verdicts: a module that waits
/// (when its imports can block it, past Syntax), and a recovering one.
pub(crate) fn needs_imports(d: Decision, through: Phase) -> bool {
    match d {
        Decision::Done(_) => false,
        Decision::Broken { recover } => recover,
        Decision::Waits => through >= Phase::Imports,
    }
}

/// Once the imports' verdicts are known (`imports_accept`: they all finished `Accept`; taken
/// as true for a module that does not need them): the verdict that still comes from them, and
/// the analysis the module gets.
pub(crate) fn after_imports(
    d: Decision,
    through: Phase,
    imports_accept: bool,
) -> (Option<Verdict>, Option<Analysis>) {
    let accept = imports_accept || !needs_imports(d, through);
    let past_imports = through >= Phase::Names;
    match d {
        Decision::Done(_) => (None, None),
        Decision::Broken { recover: false } => (None, past_imports.then_some(Analysis::Alone)),
        Decision::Broken { recover: true } => {
            (None, (accept && past_imports).then_some(Analysis::Recovering))
        }
        Decision::Waits if accept => (None, Some(Analysis::Counted)),
        Decision::Waits => (Some(Verdict::Blocked), None),
    }
}

/// What an analysis leaves: the diagnostics kept, and for a counted one the verdict, from the
/// module's own phase 1–2 diagnostics (`own`: a size limit counts too) and the analysis's. A
/// trusted module's own Types errors do not count (Elm built its package); they stay among
/// its diagnostics.
pub(crate) fn conclude(
    a: Analysis,
    own: &[Diagnostic],
    trusted: bool,
    found: Vec<Diagnostic>,
) -> (Option<Verdict>, Vec<Diagnostic>) {
    match a {
        Analysis::Counted => {
            let counts = |d: &&Diagnostic| {
                !(trusted && d.phase == Phase::Types && d.kind == DiagKind::Error)
            };
            let all: Vec<Diagnostic> = own.iter().chain(&found).filter(counts).cloned().collect();
            (Some(verdict(&all)), found)
        }
        // Its errors are real (S3); the syntax error still decides its verdict.
        Analysis::Recovering => (None, found),
        // Analyzed against no imports, its errors would be noise beside the syntax error that
        // decides it; internal errors and limits are still nuni's to see.
        Analysis::Alone => {
            (None, found.into_iter().filter(|d| d.kind != DiagKind::Error).collect())
        }
    }
}
