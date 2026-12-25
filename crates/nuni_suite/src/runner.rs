//! The runner: nuni against each test's headers, with no oracle (architecture: Conformance
//! tests; the frozen suite).

use std::path::Path;

use nuni_base::{DiagKind, Diagnostic, Phase};
use nuni_driver::{ModuleOutcome, Options, Project, ProjectResult, Retain, Verdict, check};

use crate::header::{self, Expect, Header, Region, TestCase};
use crate::{extract, load, normtype};

/// The last phase nuni checks today: no test is compared beyond it.
pub const CHECKED_THROUGH: Phase = Phase::Main;

/// Removes the header block from every module of the root package, and returns each module's
/// header (modules without one are left out).
pub fn strip_headers(project: &mut Project) -> Result<Vec<(String, Header)>, String> {
    let mut out = Vec::new();
    for m in &mut project.packages[project.root].modules {
        let Ok(text) = std::str::from_utf8(&m.bytes) else { continue };
        let len = header::block_len(text);
        if len == 0 {
            continue;
        }
        let h = header::parse(text).map_err(|e| format!("{}: {e}", m.name))?;
        out.push((m.name.clone(), h));
        m.bytes.drain(..len);
    }
    Ok(out)
}

/// nuni's verdict projected through `through`: a `Limit` or internal error raised in a later
/// phase does not decide it (the driver analyzes past rejections too). A note decides nothing,
/// so it never makes the verdict re-derived.
pub fn projected_verdict(verdict: Verdict, diags: &[Diagnostic], through: Phase) -> Verdict {
    let late = |d: &Diagnostic| {
        matches!(d.kind, DiagKind::Limit | DiagKind::Internal) && d.phase > through
    };
    if diags.iter().any(late) {
        let kept: Vec<_> = diags.iter().filter(|d| !late(d)).cloned().collect();
        nuni_driver::verdict(&kept)
    } else {
        verdict
    }
}

/// A module's first error's region, in Elm's terms: the first `Error` diagnostic of the phase
/// that rejects it (`phase`), as Elm reports only that phase's errors (plan M5: a module
/// rejected at Syntax may now carry later-phase errors too); else the first of any phase.
pub fn first_error(m: &ModuleOutcome, phase: Option<Phase>) -> Option<Region> {
    let errors = || m.diagnostics.iter().filter(|d| d.kind == DiagKind::Error);
    let d = errors().find(|d| Some(d.phase) == phase).or_else(|| errors().next())?;
    let s = m.line_index.elm_position(m.source.bytes(), d.primary.start);
    let e = m.line_index.elm_position(m.source.bytes(), d.primary.end);
    Some(Region { start: [s.line, s.col], end: [e.line, e.col] })
}

/// A test, loaded against the prelude with its headers removed.
pub struct Loaded {
    /// The project as compiled.
    pub project: Project,
    /// Each header module's name and header.
    pub headers: Vec<(String, Header)>,
}

/// Loads one test.
pub fn load_case(case: &TestCase, prelude: &Path) -> Result<Loaded, String> {
    let mut project = match case {
        TestCase::Dir(d) => load::load(d, prelude)?,
        TestCase::File(f) => {
            let bytes = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
            load::load_file(bytes, prelude)?
        }
    };
    let headers = strip_headers(&mut project)?;
    Ok(Loaded { project, headers })
}

/// What nuni answers that differs from `headers`, one line each, for a project checked
/// through `through`.
pub fn judge(
    result: &ProjectResult,
    root: usize,
    headers: &[(String, Header)],
    through: Phase,
) -> Vec<String> {
    let mut out = Vec::new();
    // An internal error fails the test wherever it is (a module stating `expect` reports it
    // below).
    for m in result.modules.iter().filter(|m| m.package == root) {
        if !headers.iter().any(|(n, h)| *n == m.name && h.expect.is_some())
            && projected_verdict(m.verdict, &m.diagnostics, through) == Verdict::Internal
        {
            out.push(format!("{}: an internal error", m.name));
        }
    }
    for (name, h) in headers {
        let Some(m) = result.modules.iter().find(|m| m.package == root && &m.name == name) else {
            out.push(format!("{name}: no such module"));
            continue;
        };
        let projected = projected_verdict(m.verdict, &m.diagnostics, through);
        let got = match projected {
            Verdict::Accept => Some(Expect::Accept),
            Verdict::Reject(p) => Some(Expect::Reject(p)),
            Verdict::Blocked => Some(Expect::Blocked),
            Verdict::ProjectError => Some(Expect::ProjectError),
            Verdict::Limit => Some(Expect::Limit),
            Verdict::Internal => None,
        };
        if let Some(want) = h.expect
            && got != Some(want)
        {
            let got = got.map_or("an internal error".to_owned(), |g| g.to_string());
            let first =
                m.diagnostics.first().map_or(String::new(), |d| format!(" ({})", d.message));
            out.push(format!("{name}: nuni says {got}, the header says {want}{first}"));
        }
        if !h.types.is_empty() {
            let types = extract::module_types(m, &result.interner);
            for (def, want) in &h.types {
                match types.get(def) {
                    Some(t) if normtype::same(t, want) == Ok(true) => {}
                    t => out.push(format!("{name}.{def}: nuni says {t:?}, the header says {want}")),
                }
            }
        }
        if !h.resolved.is_empty() {
            let digests = extract::module_digests(m, result);
            for (def, want) in &h.resolved {
                match digests.get(def) {
                    Some(d) if d.trim() == want => {}
                    d => out
                        .push(format!("{name}.{def}: nuni resolves {d:?}, the header says {want}")),
                }
            }
        }
        if let Some(want) = h.region {
            let phase = match projected {
                Verdict::Reject(p) => Some(p),
                _ => None,
            };
            let got = first_error(m, phase);
            if got != Some(want) {
                let got = got.map_or("no error".to_owned(), |r| r.to_string());
                out.push(format!("{name}: nuni's first error is at {got}, the header says {want}"));
            }
        }
    }
    out
}

/// Runs one test through its phase (at most `cap`): its disagreements with its headers.
pub fn run_case(case: &TestCase, prelude: &Path, cap: Phase) -> Result<Vec<String>, String> {
    let Loaded { project, headers } = load_case(case, prelude)?;
    if !headers.iter().any(|(_, h)| h.expect.is_some()) {
        return Err("no module has an `-- expect:` header".into());
    }
    let through = header::test_phase(headers.iter().map(|(_, h)| h), cap);
    let result =
        check(&project, &Options { retain: Retain::TypedIr, through, ..Options::default() });
    Ok(judge(&result, project.root, &headers, through))
}

/// How a run over a tests directory ended.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Tests run.
    pub tests: usize,
    /// Disagreements and load errors, each prefixed by its test's path.
    pub failures: Vec<String>,
}

/// Runs every test under `dir` against `prelude`.
pub fn run(dir: &Path, prelude: &Path, cap: Phase) -> Result<Outcome, String> {
    let mut out = Outcome::default();
    for case in header::test_cases(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        out.tests += 1;
        let rel = case.path().strip_prefix(dir).unwrap_or(case.path()).display().to_string();
        match run_case(&case, prelude, cap) {
            Ok(lines) => out.failures.extend(lines.into_iter().map(|l| format!("{rel}: {l}"))),
            Err(e) => out.failures.push(format!("{rel}: {e}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuni_base::{FileId, Span, codes};
    use nuni_driver::{ModuleSource, Package};

    #[test]
    fn a_late_note_does_not_re_derive_the_verdict() {
        let at = Span::new(FileId(0), 7, 8);
        let note = Diagnostic::note(Phase::Imports, codes::BLOCKED_BY, at, "`B` has problems");
        assert_eq!(projected_verdict(Verdict::Blocked, &[note], Phase::Syntax), Verdict::Blocked);
        // A late limit still does.
        let limit = Diagnostic::limit(Phase::Types, codes::WORK_LIMIT, at, "spent");
        assert_eq!(projected_verdict(Verdict::Limit, &[limit], Phase::Names), Verdict::Accept);
    }

    #[test]
    fn a_note_is_no_first_error() {
        let module = |name: &str, imports: &str| ModuleSource {
            name: name.into(),
            bytes: format!("module {name} exposing (..)\n\n{imports}\n\nx =\n    y\n").into_bytes(),
            in_source_dir: true,
        };
        let project = Project {
            packages: vec![Package {
                name: "app".into(),
                modules: vec![module("A", "import B\n"), module("B", "")],
                ..Package::default()
            }],
            root: 0,
        };
        let result = check(&project, &Options::default());
        let a = &result.modules[0];
        assert_eq!((a.name.as_str(), a.verdict), ("A", Verdict::Blocked));
        assert_eq!(a.diagnostics.len(), 1, "{:?}", a.diagnostics);
        assert_eq!(first_error(a, None), None);
    }
}
