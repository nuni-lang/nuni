//! Conformance tests (architecture: Data formats, "Conformance tests") against the oracle: the
//! runner that checks each test against nuni, the oracle and its headers, and spec coverage.
//! The header format, the loader and the oracle-free runner are `nuni_suite`'s.

use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_suite::header::{Expect, Header, TestCase, case_headers, test_cases, test_phase};
use nuni_suite::normtype::same;

use crate::record::Verdict;

/// The record a module meeting `expect` has: its verdict and rejecting phase.
pub fn expect_record(expect: Expect) -> (Verdict, Option<Phase>) {
    match expect {
        Expect::Accept => (Verdict::Accept, None),
        Expect::Reject(p) => (Verdict::Reject, Some(p)),
        Expect::Blocked => (Verdict::Blocked, None),
        Expect::ProjectError => (Verdict::ProjectError, None),
        Expect::Limit => (Verdict::Limit, None),
    }
}

/// One conformance test's outcome.
#[derive(Debug)]
pub struct TestOutcome {
    /// The test file, relative to the tests directory.
    pub name: String,
    /// The comparison report.
    pub report: crate::run::Report,
}

/// Copies the test at `src` (a directory) to `dst` with every module's header block removed:
/// what both sides compile.
fn materialize(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    for e in std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
        let p = e.map_err(|e| e.to_string())?.path();
        let to = dst.join(p.file_name().expect("a name"));
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "elm-stuff") {
                materialize(&p, &to)?;
            }
        } else if p.extension().is_some_and(|x| x == "elm") {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            std::fs::write(&to, nuni_suite::header::strip(&text)).map_err(|e| e.to_string())?;
        } else {
            std::fs::copy(&p, &to).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(())
}

/// A conformance test ready to run: its headers, read from the test, and the project both
/// sides compile, materialized with the headers removed.
pub struct Prepared {
    /// The test's path relative to the tests directory.
    pub rel: String,
    /// The test.
    pub case: TestCase,
    /// Each header module's name and header.
    pub headers: Vec<(String, Header)>,
    /// The materialized project.
    pub project: PathBuf,
    /// The phase it is compared through.
    pub through: Phase,
}

/// Every conformance test under `dir`, prepared to run through its phase (at most `cap`).
/// Whether the tests prepared must cite a rule: conformance tests do; `freeze` also takes
/// tests that cite none (the bank), frozen through `cap`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rules {
    Required,
    Optional,
}

fn prepare_all(
    oracle: &crate::oracle::Oracle,
    dir: &Path,
    cap: Phase,
    rules: Rules,
) -> Result<Vec<Prepared>, String> {
    let repo = dir
        .canonicalize()
        .ok()
        .and_then(|d| d.ancestors().find(|a| a.join("parity").is_dir()).map(Path::to_path_buf));
    let prelude =
        repo.as_ref().map_or_else(|| PathBuf::from("tests/prelude"), |r| r.join("tests/prelude"));
    let mut out = Vec::new();
    for case in test_cases(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let rel = case.path().strip_prefix(dir).expect("under dir").to_string_lossy().into_owned();
        let headers = nuni_suite::runner::load_case(&case, &prelude)
            .map_err(|e| format!("{rel}: {e}"))?
            .headers;
        if rules == Rules::Required
            && !headers.iter().any(|(_, h)| !h.rules.is_empty() && h.expect.is_some())
        {
            return Err(format!(
                "{rel}: a conformance test needs `-- nuni-test:` and `-- expect:` lines"
            ));
        }
        let through = test_phase(headers.iter().map(|(_, h)| h), cap);
        let project = oracle.root.join("conformance").join(rel.replace(['/', '.'], "_"));
        if project.exists() {
            std::fs::remove_dir_all(&project).map_err(|e| format!("{}: {e}", project.display()))?;
        }
        match &case {
            TestCase::Dir(d) => materialize(d, &project)?,
            TestCase::File(file) => {
                let src = std::fs::read_to_string(file).map_err(|e| format!("{rel}: {e}"))?;
                std::fs::create_dir_all(project.join("src")).map_err(|e| e.to_string())?;
                std::fs::write(project.join("elm.json"), nuni_suite::header::TEST_ELM_JSON)
                    .map_err(|e| e.to_string())?;
                std::fs::write(project.join("src/Main.elm"), nuni_suite::header::strip(&src))
                    .map_err(|e| e.to_string())?;
            }
        }
        out.push(Prepared { rel, case, headers, project, through });
    }
    Ok(out)
}

/// Runs every conformance test under `dir`, each through its [`test_phase`] (at most `cap`):
/// each test is materialized under `$NUNI_CACHE/conformance/` with its headers removed (a
/// single file as the `Main` module of a one-module application), and nuni and the oracle are
/// checked against each other and the oracle against the headers.
pub fn run_all(
    oracle: &crate::oracle::Oracle,
    dir: &Path,
    cap: Phase,
    hooks: &crate::run::Hooks,
) -> Result<Vec<TestOutcome>, String> {
    // The repository: the nearest ancestor holding `parity/`, so a subdirectory of the tests
    // can be run too; a ledger entry names its test relative to `tests/conformance`.
    let repo = dir
        .canonicalize()
        .ok()
        .and_then(|d| d.ancestors().find(|a| a.join("parity").is_dir()).map(Path::to_path_buf));
    let ledger = match &repo {
        Some(r) => crate::ledger::load(r)?,
        None => Vec::new(),
    };
    let tests_root = repo.as_ref().map(|r| r.join("tests/conformance"));
    let mut out = Vec::new();
    for Prepared { rel, case, headers, project, through } in
        prepare_all(oracle, dir, cap, Rules::Required)?
    {
        let mut report = crate::run::run_project(oracle, &project, through, hooks)
            .map_err(|e| format!("{rel}: {e}"))?;
        check_headers(&headers, through, &mut report);
        if let Some((module, header)) = headers.iter().find(|(_, h)| h.ledger.is_some()) {
            let id = header.ledger.as_deref().expect("found by it");
            let from_root = tests_root
                .as_ref()
                .and_then(|r| {
                    case.path()
                        .canonicalize()
                        .ok()?
                        .strip_prefix(r)
                        .ok()
                        .map(|p| p.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| rel.clone());
            // A deviation in a later phase than this comparison reaches cannot show here:
            // judged only where it is visible.
            // (Its rules' phase, uncapped: a types deviation that keeps the verdict.)
            let later = test_phase([header], Phase::Main) > through
                || matches!(
                    header.expect.map(expect_record),
                    Some((_, Some(p))) if p > through
                );
            if later {
                // Not judged here: whatever the oracle could not compare (it crashes on the
                // deviations ledgered as crashes) is unjudged at this phase.
                let lines = std::mem::take(&mut report.not_comparable);
                report.unjudged.extend(lines);
            } else {
                judge_ledgered(&ledger, id, &from_root, module, header, &mut report)?;
            }
        }
        out.push(TestOutcome { name: rel, report });
    }
    Ok(out)
}

/// How a `freeze` ended.
#[derive(Debug, Default)]
pub struct Frozen {
    /// Tests that gained lines.
    pub tests: usize,
    /// Lines written.
    pub lines: usize,
    /// Tests left as they are, with why (ledgered, not comparable).
    pub skipped: Vec<String>,
    /// Tests kept at their phase, though the oracle's verdicts would allow a later one: nuni
    /// answers differently there (a ledgered deviation, judged by its own test).
    pub held: Vec<String>,
    /// Lines freeze would have had to change: a frozen answer the oracle no longer gives.
    pub refused: Vec<String>,
}

/// `nuni_parity freeze`: writes the reference answer (the oracle, after the ledger) into
/// every module of every conformance test under `dir` (architecture: Conformance tests).
/// `expect` where missing; when adding them leaves every module's verdict as it is through the
/// test's phase, `expect-type` (through Types) or else `expect-resolved` (through Names) for
/// every top-level definition of an accepted module; `expect-region` where nuni's first error
/// is the oracle's. A ledgered test is left as it is. An existing line the oracle contradicts
/// is reported, never rewritten.
pub fn freeze(oracle: &crate::oracle::Oracle, dir: &Path, cap: Phase) -> Result<Frozen, String> {
    use crate::run::project as at;
    let mut out = Frozen::default();
    for prepared in prepare_all(oracle, dir, cap, Rules::Optional)? {
        let Prepared { rel, case, headers, project, through } = prepared;
        if headers.iter().any(|(_, h)| h.ledger.is_some()) {
            out.skipped.push(format!("{rel}: ledgered"));
            continue;
        }
        let report = crate::run::run_project(oracle, &project, cap, &Default::default())
            .map_err(|e| format!("{rel}: {e}"))?;
        let files = nuni_suite::load::module_files(&case)?;
        let records: Vec<_> = files
            .iter()
            .map(|(name, _)| {
                let o = report.oracle.iter().find(|r| &r.module == name);
                let n = report.nuni.iter().find(|r| &r.module == name);
                (o, n)
            })
            .collect();
        if let Some((name, _)) = files.iter().zip(&records).find_map(|(f, (o, _))| {
            o.is_none_or(|o| {
                !matches!(
                    o.verdict,
                    Verdict::Accept | Verdict::Reject | Verdict::Blocked | Verdict::ProjectError
                )
            })
            .then_some(f)
        }) {
            out.skipped.push(format!("{rel}: {name} is not comparable"));
            continue;
        }
        // Adding types or digests raises the test's phase: only when no verdict changes and
        // nuni agrees with the oracle there too (a deviation beyond the test's phase, such as
        // a declined Elm accident, belongs to a ledgered test of its own).
        let same_through = |p: Phase| {
            records.iter().all(|(o, n)| {
                let o = o.expect("comparable");
                at(o, p) == at(o, through) && n.is_some_and(|n| at(n, p) == at(o, p))
            })
        };
        let (types, digests) = if same_through(cap.min(Phase::Types)) && cap >= Phase::Types {
            (true, true)
        } else {
            (false, through <= Phase::Names && same_through(Phase::Names))
        };
        let unchanged = |p: Phase| {
            records
                .iter()
                .all(|(o, _)| at(o.expect("comparable"), p) == at(o.expect("comparable"), through))
        };
        if through < cap.min(Phase::Types) && !types && unchanged(cap.min(Phase::Types)) {
            let line = format!(
                "{rel}: nuni and the oracle differ through {}",
                cap.min(Phase::Types).as_str()
            );
            // Held only where a ledger rule reaches (`ill-typed-recursive-group`: an
            // unannotated recursive group in each module that differs); any other difference
            // is a nuni bug to fix.
            let top = cap.min(Phase::Types);
            let explained = files.iter().zip(&records).all(|((name, _), (o, n))| {
                let o = o.expect("comparable");
                n.is_some_and(|n| at(n, top) == at(o, top))
                    || report.facts.unannotated_recursive.get(name).is_some_and(|g| !g.is_empty())
            });
            if explained {
                out.held.push(line);
            } else {
                out.refused.push(format!("{line}, and no ledger rule explains it"));
            }
        }
        let mut changed = 0;
        for ((name, path), (o, n)) in files.iter().zip(&records) {
            let o = o.expect("checked");
            let h =
                headers.iter().find(|(m, _)| m == name).map(|(_, h)| h.clone()).unwrap_or_default();
            let mut lines = Vec::new();
            let (v, p) = at(o, through);
            let Some(want) = expect_of(v, p) else { continue };
            match h.expect {
                // The header is compared with the oracle's own verdict: one beyond the
                // test's phase is not frozen as the projection.
                None if (v, p) != (o.verdict, o.phase) => out.refused.push(format!(
                    "{rel}: {name}: the oracle says {:?} {:?}, beyond the test's phase; state it by hand",
                    o.verdict, o.phase
                )),
                None => lines.push(format!("-- expect: {want}")),
                Some(e) if e == want => {}
                Some(e) => out
                    .refused
                    .push(format!("{rel}: {name}: the header says {e}, the oracle {want}")),
            }
            if o.verdict == Verdict::Accept {
                // The definitions the harness compares: those nuni has too.
                let theirs = n.map(|n| (&n.types, &n.resolved));
                if types {
                    for (def, t) in
                        o.types.iter().filter(|(d, _)| theirs.is_some_and(|t| t.0.contains_key(*d)))
                    {
                        match h.types.iter().find(|(d, _)| d == def) {
                            None => lines.push(format!("-- expect-type: {def} : {t}")),
                            Some((_, w)) if same(w, t).unwrap_or(false) => {}
                            Some((_, w)) => out.refused.push(format!(
                                "{rel}: {name}.{def}: the header says {w}, the oracle {t}"
                            )),
                        }
                    }
                }
                if digests {
                    for (def, d) in o
                        .resolved
                        .iter()
                        .filter(|(d, _)| theirs.is_some_and(|t| t.1.contains_key(*d)))
                    {
                        match h.resolved.iter().find(|(x, _)| x == def) {
                            None => lines.push(format!("-- expect-resolved: {def} = {}", d.trim())),
                            Some((_, w)) if w == d.trim() => {}
                            Some((_, w)) => out.refused.push(format!(
                                "{rel}: {name}.{def}: the header resolves {w}, the oracle {d}"
                            )),
                        }
                    }
                }
            }
            if let Some(r) = h.region
                && o.first_error.map(|e| (e.start, e.end)) != Some((r.start, r.end))
            {
                out.refused.push(format!(
                    "{rel}: {name}: the header's region is {r}, the oracle's {:?}",
                    o.first_error
                ));
            }
            if h.region.is_none()
                && v == Verdict::Reject
                && let (Some(a), Some(b)) = (o.first_error, n.and_then(|n| n.first_error))
                && a == b
            {
                lines.push(format!(
                    "-- expect-region: {}:{}-{}:{}",
                    a.start[0], a.start[1], a.end[0], a.end[1]
                ));
            }
            if lines.is_empty() {
                continue;
            }
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let len = nuni_suite::header::block_len(&text);
            let mut new = String::with_capacity(text.len() + 64 * lines.len());
            new.push_str(&text[..len]);
            if len > 0 && !text[..len].ends_with('\n') {
                new.push('\n');
            }
            for l in &lines {
                new.push_str(l);
                new.push('\n');
            }
            new.push_str(&text[len..]);
            // A leading comment that reads like a header line would join the block.
            if nuni_suite::header::strip(&new) != nuni_suite::header::strip(&text) {
                out.refused
                    .push(format!("{rel}: {name}: a header here would change the compiled module"));
                continue;
            }
            std::fs::write(path, new).map_err(|e| format!("{}: {e}", path.display()))?;
            out.lines += lines.len();
            changed += 1;
        }
        out.tests += usize::from(changed > 0);
    }
    Ok(out)
}

/// The expectation a record meets, if it is one a header can state.
fn expect_of(v: Verdict, p: Option<Phase>) -> Option<Expect> {
    Some(match (v, p) {
        (Verdict::Accept, _) => Expect::Accept,
        (Verdict::Reject, Some(p)) => Expect::Reject(p),
        (Verdict::Blocked, _) => Expect::Blocked,
        (Verdict::ProjectError, _) => Expect::ProjectError,
        (Verdict::Limit, _) => Expect::Limit,
        _ => return None,
    })
}

/// The oracle against each module's header, unless it cites a ledger entry: its verdict,
/// digests (through Names and on), types (through Types) and first-error region.
fn check_headers(headers: &[(String, Header)], through: Phase, report: &mut crate::run::Report) {
    for (module, h) in headers.iter().filter(|(_, h)| h.ledger.is_none()) {
        let Some(o) = report.oracle.iter().find(|r| &r.module == module) else { continue };
        // An excluded record is already counted as not comparable.
        if o.verdict == Verdict::Excluded {
            continue;
        }
        let mut lines = Vec::new();
        if let Some(expect) = h.expect
            && (o.verdict, o.phase) != expect_record(expect)
        {
            lines.push(format!(
                "{module}: the oracle says {:?} {:?}, the header says {expect}",
                o.verdict, o.phase
            ));
        }
        for (def, want) in h.resolved.iter().filter(|_| through >= Phase::Names) {
            match o.resolved.get(def) {
                Some(got) if got.trim() == want => {}
                got => lines.push(format!(
                    "{module}.{def}: the oracle resolves {got:?}, the header says {want}"
                )),
            }
        }
        for (def, want) in h.types.iter().filter(|_| through >= Phase::Types) {
            match o.types.get(def) {
                Some(got) if same(got, want).unwrap_or(false) => {}
                got => lines.push(format!(
                    "{module}.{def}: the oracle says {got:?}, the header says {want}"
                )),
            }
        }
        if let Some(want) = h.region {
            let got =
                o.first_error.map(|r| nuni_suite::header::Region { start: r.start, end: r.end });
            if got != Some(want) {
                lines.push(format!(
                    "{module}: the oracle's first error is at {got:?}, the header says {want}"
                ));
            }
        }
        report.mismatches.extend(lines);
    }
}

/// A test citing a ledger entry: the entry must exist and name this test; the oracle's
/// disagreement on the header module is expected, so that module is judged by nuni against
/// the header alone (M1 CP6 N3). An entry the oracle does not need (it agrees with the
/// header) is a mismatch: the ledger must not hold stale entries.
fn judge_ledgered(
    ledger: &[crate::ledger::Entry],
    id: &str,
    rel: &str,
    module: &str,
    header: &Header,
    report: &mut crate::run::Report,
) -> Result<(), String> {
    let entry = ledger
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("{rel}: unknown ledger entry {id}"))?;
    if entry.test != rel {
        return Err(format!("{rel}: ledger entry {id} names the test {}", entry.test));
    }
    // The module's own lines: `Module: …` and `Module.def: …` (a lower-case definition),
    // not those of a module `Module.Sub`.
    let ours = |l: &String| match l.strip_prefix(module) {
        Some(rest) => {
            rest.starts_with(':')
                || rest
                    .strip_prefix('.')
                    .is_some_and(|d| d.starts_with(|c: char| c.is_lowercase()) && d.contains(':'))
        }
        None => false,
    };
    // When the oracle crashed on the header module, the crash took the whole build down: every
    // module's oracle failure belongs to the entry too. Other lines concern their modules.
    let crashed = report.not_comparable.iter().any(|l| ours(l) && l.contains("oracle-failure"));
    let ours = |l: &String| ours(l) || (crashed && l.contains("oracle-failure"));
    let disagreed = report.mismatches.iter().chain(&report.not_comparable).any(&ours);
    report.mismatches.retain(|l| !ours(l));
    report.not_comparable.retain(|l| !ours(l));
    if !disagreed {
        report
            .mismatches
            .push(format!("{module}: the oracle agrees with nuni here: ledger {id} is not needed"));
        return Ok(());
    }
    let nuni = report.nuni.iter().find(|r| r.module == module);
    let Some(want) = header.expect.map(expect_record) else {
        return Err(format!("{rel}: a ledgered test needs `-- expect:`"));
    };
    match nuni {
        Some(r) if (r.verdict, r.phase) == want => {
            report.matched += 1;
            report.ledger_fired.push(id.to_owned());
        }
        got => report.mismatches.push(format!(
            "{module}: nuni says {:?}, the header says {:?} (ledger {id})",
            got.map(|r| (r.verdict, r.phase)),
            want
        )),
    }
    Ok(())
}

/// The rule IDs a spec chapter defines: every `**[id]**`.
pub fn spec_rules(markdown: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = markdown;
    while let Some(i) = rest.find("**[") {
        rest = &rest[i + 3..];
        if let Some(j) = rest.find("]**") {
            let id = &rest[..j];
            if !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
            {
                out.push(id.to_owned());
            }
            rest = &rest[j + 3..];
        }
    }
    out
}

/// Checks that every rule in `spec_dir/*.md` is cited by at least one test under `tests_dir`,
/// and every cited rule exists. Returns the problems found.
pub fn spec_coverage(spec_dir: &Path, tests_dir: &Path) -> Result<Vec<String>, String> {
    let mut rules = std::collections::BTreeMap::<String, usize>::new();
    let mut chapters: Vec<_> = std::fs::read_dir(spec_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .collect();
    chapters.sort();
    let mut problems = Vec::new();
    for ch in chapters.iter().filter(|p| p.extension().is_some_and(|x| x == "md")) {
        for id in spec_rules(&std::fs::read_to_string(ch).map_err(|e| e.to_string())?) {
            if rules.insert(id.clone(), 0).is_some() {
                problems.push(format!("rule {id} is defined twice"));
            }
        }
    }
    for case in test_cases(tests_dir).map_err(|e| e.to_string())? {
        let t = case.path().to_path_buf();
        for (_, header) in case_headers(&case)? {
            for r in header.rules {
                match rules.get_mut(&r) {
                    Some(n) => *n += 1,
                    None => problems.push(format!("{} cites unknown rule {r}", t.display())),
                }
            }
        }
    }
    problems.extend(
        rules
            .iter()
            .filter(|(_, n)| **n == 0)
            .map(|(id, _)| format!("rule {id} has no conformance test")),
    );
    // Every ledger entry's test exists and cites it.
    for e in crate::ledger::load(&spec_dir.join("../.."))? {
        let path = tests_dir.join(&e.test);
        let case =
            if path.is_dir() { TestCase::Dir(path.clone()) } else { TestCase::File(path.clone()) };
        let cites = case_headers(&case)
            .is_ok_and(|hs| hs.iter().any(|(_, h)| h.ledger.as_deref() == Some(e.id.as_str())));
        if !cites {
            problems.push(format!("ledger entry {}: its test {} does not cite it", e.id, e.test));
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oracle_is_checked_against_every_header_line() {
        let mut o = crate::record::Record::new("p", "Main", Verdict::Reject);
        o.phase = Some(Phase::Types);
        o.first_error = Some(crate::record::Region { start: [5, 1], end: [5, 4] });
        o.types.insert("f".into(), "t0 -> t0".into());
        o.resolved.insert("f".into(), "d".into());
        let mismatches = |header: &str| {
            let h = nuni_suite::header::parse(header).unwrap();
            let mut r = crate::run::Report { oracle: vec![o.clone()], ..Default::default() };
            check_headers(&[("Main".into(), h)], Phase::Types, &mut r);
            r.mismatches.len()
        };
        let right = "-- expect: reject types\n-- expect-type: f : t0 -> t0\n-- expect-resolved: f = d\n-- expect-region: 5:1-5:4\n";
        assert_eq!(mismatches(right), 0);
        assert_eq!(mismatches("-- expect: accept\n"), 1);
        assert_eq!(mismatches("-- expect: reject types\n-- expect-type: f : t0\n"), 1);
        assert_eq!(mismatches("-- expect: reject types\n-- expect-resolved: f = e\n"), 1);
        assert_eq!(mismatches("-- expect: reject types\n-- expect-region: 5:1-5:5\n"), 1);
        // A ledgered header is judged on nuni instead.
        assert_eq!(mismatches("-- expect: accept\n-- ledger: x\n"), 0);
    }

    fn ledgered(nuni: Verdict, oracle_line: Option<&str>) -> Result<crate::run::Report, String> {
        let ledger = crate::ledger::parse(
            "[[entry]]\nid = \"e\"\nkind = \"exclude\"\nversions = \"0.19.1\"\ndescription = \"d\"\ntest = \"t.elm\"\n",
        )
        .unwrap();
        let header = nuni_suite::header::parse("-- expect: limit\n-- ledger: e\n").unwrap();
        let mut r = crate::run::Report {
            nuni: vec![crate::record::Record::new("p", "Main", nuni)],
            ..Default::default()
        };
        r.not_comparable.extend(oracle_line.map(str::to_owned));
        // Another module's lines are kept.
        r.mismatches.push("Main.Sub: oracle accept, nuni reject (names)".into());
        judge_ledgered(&ledger, "e", "t.elm", "Main", &header, &mut r).map(|()| r)
    }

    #[test]
    fn a_ledgered_test_is_judged_on_nuni_against_its_header() {
        let disagree = Some("Main: oracle accept, nuni limit");
        let r = ledgered(Verdict::Limit, disagree).unwrap();
        assert_eq!((r.matched, r.ledger_fired.as_slice()), (1, &["e".to_owned()][..]));
        assert_eq!(r.mismatches, ["Main.Sub: oracle accept, nuni reject (names)"]);
        assert!(r.not_comparable.is_empty());
        // nuni disagreeing with the header is a mismatch.
        let r = ledgered(Verdict::Accept, disagree).unwrap();
        assert!(
            r.mismatches.iter().any(|m| m.contains("the header says") && m.contains("ledger e")),
            "{:?}",
            r.mismatches
        );
        // An entry the oracle does not need (it agrees) is a mismatch.
        let r = ledgered(Verdict::Limit, None).unwrap();
        assert!(r.mismatches.iter().any(|m| m.contains("is not needed")), "{:?}", r.mismatches);
        // An unknown entry, or one naming another test, is an error.
        let ledger = crate::ledger::parse(
            "[[entry]]\nid = \"e\"\nkind = \"exclude\"\ntest = \"other.elm\"\n",
        )
        .unwrap();
        let header = nuni_suite::header::parse("-- expect: limit\n-- ledger: e\n").unwrap();
        let mut r = crate::run::Report::default();
        assert!(judge_ledgered(&ledger, "e", "t.elm", "Main", &header, &mut r).is_err());
        assert!(judge_ledgered(&ledger, "x", "t.elm", "Main", &header, &mut r).is_err());
    }

    #[test]
    fn finds_rule_ids_and_ignores_other_bold_text() {
        let md = "**[lex.a]** text **bold** and **[lex.b-c]**, not **[Not An Id]**.";
        assert_eq!(spec_rules(md), ["lex.a", "lex.b-c"]);
    }
}
