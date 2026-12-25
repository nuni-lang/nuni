//! What a check reports (architecture: the listing and exit policy): which modules are listed,
//! whose diagnostics are printed, each one's line, and the exit code. The CLI renders it, the
//! self-snapshot records it and the harness reads its "listed" rule, so the three cannot
//! disagree about what nuni says.

use crate::{Project, ProjectResult, Verdict};

/// A check's report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// Every listed module, in result order.
    pub modules: Vec<Listed>,
    /// 0, or 1 when a module that is not shadowed is not `Accept`.
    pub exit: u8,
}

/// One listed module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed {
    /// Its index in [`ProjectResult::modules`].
    pub module: usize,
    /// Whether its diagnostics are printed.
    pub diagnostics: bool,
    /// Its line, if it gets one.
    pub line: Option<Line>,
}

/// A listed module's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// A root module and its verdict.
    Root(Verdict),
    /// A module a direct dependency's module of the same name shadows, by package index: Elm
    /// never reads it, so it has no verdict of its own.
    Shadowed(usize),
    /// A dependency module nuni does not accept: Elm built it, so this is a nuni bug.
    Dependency(Verdict),
    /// An accepted dependency module with type errors nuni finds: a nuni bug, or an Elm
    /// accident the ledger records.
    DependencyTypeErrors,
}

/// The report for `result`, `check`'s of `project`. A module read only through syntax-broken
/// modules (`ModuleOutcome::hidden`) is one Elm never reads, so it is not listed. A root
/// module is always listed with its diagnostics; an accepted dependency module only when it
/// has type errors.
pub fn listing(project: &Project, result: &ProjectResult) -> Listing {
    let mut failed = false;
    let mut modules = Vec::new();
    for (i, m) in result.modules.iter().enumerate().filter(|(_, m)| !m.hidden) {
        let root = m.package == project.root;
        failed |= m.verdict != Verdict::Accept && m.shadowed_by.is_none();
        let type_errors = m.diagnostics.iter().any(|d| d.phase == nuni_base::Phase::Types);
        let line = match m.shadowed_by {
            Some(dep) => Some(Line::Shadowed(dep)),
            None if root => Some(Line::Root(m.verdict)),
            None if m.verdict != Verdict::Accept => Some(Line::Dependency(m.verdict)),
            None if type_errors => Some(Line::DependencyTypeErrors),
            None => None,
        };
        let diagnostics = root || m.verdict != Verdict::Accept || type_errors;
        modules.push(Listed { module: i, diagnostics, line });
    }
    Listing { modules, exit: u8::from(failed) }
}
