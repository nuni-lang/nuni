//! Conformance tests (architecture: Data formats, "Conformance tests"): their headers, the
//! runner that checks each test against nuni and the oracle, and spec coverage.
//!
//! A test file (or a test directory's `Main.elm`) starts with header comment lines:
//!
//! ```text
//! -- nuni-test: <rule-id>[, <rule-id>]*
//! -- expect: accept | reject <phase> | blocked | project-error | limit
//! -- expect-type: <def> : <normalized type>          (zero or more)
//! -- expect-resolved: <def> = <resolution digest>     (zero or more)
//! -- ledger: <id>                                     (when the oracle disagrees)
//! ```
//!
//! Header lines are leading `--` comments; the header ends at the first other line.

use std::path::{Path, PathBuf};

use nuni_base::Phase;

use crate::record::Verdict;

/// What a test expects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Expect {
    /// The module is accepted.
    Accept,
    /// The module is rejected in this phase.
    Reject(Phase),
    /// An import of the module did not compile (or a dependency's module shadows it).
    Blocked,
    /// The module is in an import cycle.
    ProjectError,
    /// nuni stops at an implementation limit (only with a ledger entry: Elm has none).
    Limit,
}

impl Expect {
    /// The record a module meeting the expectation has: its verdict and rejecting phase.
    pub fn record(&self) -> (Verdict, Option<Phase>) {
        match *self {
            Expect::Accept => (Verdict::Accept, None),
            Expect::Reject(p) => (Verdict::Reject, Some(p)),
            Expect::Blocked => (Verdict::Blocked, None),
            Expect::ProjectError => (Verdict::ProjectError, None),
            Expect::Limit => (Verdict::Limit, None),
        }
    }
}

/// A parsed header.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Header {
    /// Spec rule IDs the test covers.
    pub rules: Vec<String>,
    /// The expected verdict, if stated.
    pub expect: Option<Expect>,
    /// Expected normalized types: `(definition, type)`.
    pub types: Vec<(String, String)>,
    /// Expected resolution digests: `(definition, digest)`.
    pub resolved: Vec<(String, String)>,
    /// A ledger entry that explains an oracle disagreement.
    pub ledger: Option<String>,
}

/// Parses a header. Unknown `-- key:` lines are errors, so typos never pass silently.
pub fn parse_header(text: &str) -> Result<Header, String> {
    let mut h = Header::default();
    for (n, line) in text.lines().enumerate() {
        let Some(rest) = line.strip_prefix("-- ") else { break };
        let Some((key, value)) = rest.split_once(':') else { break };
        let value = value.trim();
        let at = |e: String| format!("header line {}: {e}", n + 1);
        match key.trim() {
            "nuni-test" => h
                .rules
                .extend(value.split(',').map(|r| r.trim().to_owned()).filter(|r| !r.is_empty())),
            "expect" => {
                let mut words = value.split_whitespace();
                h.expect = Some(match (words.next(), words.next(), words.next()) {
                    (Some("accept"), None, None) => Expect::Accept,
                    (Some("blocked"), None, None) => Expect::Blocked,
                    (Some("project-error"), None, None) => Expect::ProjectError,
                    (Some("limit"), None, None) => Expect::Limit,
                    (Some("reject"), Some(p), None) => Expect::Reject(
                        Phase::parse(p).ok_or_else(|| at(format!("unknown phase {p:?}")))?,
                    ),
                    _ => return Err(at(format!("bad expect {value:?}"))),
                });
            }
            "expect-type" => {
                let (def, ty) = value
                    .split_once(':')
                    .ok_or_else(|| at("expect-type needs `def : type`".into()))?;
                h.types.push((def.trim().to_owned(), ty.trim().to_owned()));
            }
            "expect-resolved" => {
                let (def, digest) = value
                    .split_once('=')
                    .ok_or_else(|| at("expect-resolved needs `def = digest`".into()))?;
                h.resolved.push((def.trim().to_owned(), digest.trim().to_owned()));
            }
            "ledger" => h.ledger = Some(value.to_owned()),
            other => return Err(at(format!("unknown header key {other:?}"))),
        }
    }
    Ok(h)
}

/// One conformance test's outcome.
#[derive(Debug)]
pub struct TestOutcome {
    /// The test file, relative to the tests directory.
    pub name: String,
    /// The comparison report.
    pub report: crate::run::Report,
}

/// One conformance test: a single `.elm` file (the `Main` module of a one-module application),
/// or a directory with its own `elm.json` (an application or a package, any `name`), whose
/// header is in the module that starts with `-- nuni-test:`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TestCase {
    /// A single-file test.
    File(PathBuf),
    /// A directory test.
    Dir(PathBuf),
}

impl TestCase {
    /// The test's path.
    pub fn path(&self) -> &Path {
        match self {
            TestCase::File(p) | TestCase::Dir(p) => p,
        }
    }

    /// The source text carrying the header.
    pub fn header_source(&self) -> Result<String, String> {
        match self {
            TestCase::File(p) => {
                std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
            }
            TestCase::Dir(d) => {
                let mut files = Vec::new();
                collect_elm(d, &mut files).map_err(|e| format!("{}: {e}", d.display()))?;
                files.sort();
                files
                    .iter()
                    .filter_map(|f| std::fs::read_to_string(f).ok())
                    .find(|t| t.starts_with("-- nuni-test:"))
                    .ok_or_else(|| {
                        format!("{}: no module starts with `-- nuni-test:`", d.display())
                    })
            }
        }
    }
}

fn collect_elm(d: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(d)? {
        let p = e?.path();
        if p.is_dir() {
            collect_elm(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "elm") {
            out.push(p);
        }
    }
    Ok(())
}

/// All conformance tests under `dir`, in path order: directories with an `elm.json` are one
/// test each; other `.elm` files are single-file tests.
pub fn test_cases(dir: &Path) -> std::io::Result<Vec<TestCase>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if d != dir && d.join("elm.json").exists() {
            out.push(TestCase::Dir(d));
            continue;
        }
        for e in std::fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "elm") {
                out.push(TestCase::File(p));
            }
        }
    }
    out.sort_by(|a, b| a.path().cmp(b.path()));
    Ok(out)
}

/// The phase a test is compared through (plan M2-D4): the last phase its cited rules' spec
/// chapters cover (lexical structure, layout and grammar are Syntax), its expected rejection's
/// phase, and Types when it states types; never beyond `cap`.
pub fn test_phase(header: &Header, cap: Phase) -> Phase {
    let chapter = |rule: &str| match rule.split('.').next().unwrap_or("") {
        "lex" | "layout" | "grammar" | "limits" => Phase::Syntax,
        "modules" | "imports" => Phase::Imports,
        "names" => Phase::Names,
        "patterns" => Phase::Patterns,
        "main" => Phase::Main,
        _ => Phase::Types,
    };
    let mut phase = header.rules.iter().map(|r| chapter(r)).max().unwrap_or(Phase::Types);
    match header.expect {
        Some(Expect::Reject(p)) => phase = phase.max(p),
        // Elm decides both from the import graph.
        Some(Expect::Blocked | Expect::ProjectError) => phase = phase.max(Phase::Imports),
        _ => {}
    }
    if !header.resolved.is_empty() {
        phase = phase.max(Phase::Names);
    }
    if !header.types.is_empty() {
        phase = phase.max(Phase::Types);
    }
    phase.min(cap)
}

/// The `elm.json` of a one-module test application: elm/core and elm/json, which the oracle's
/// shared home holds ([`TEST_APP_DEPENDENCIES`]).
pub const TEST_ELM_JSON: &str = r#"{
    "type": "application",
    "source-directories": ["src"],
    "elm-version": "0.19.1",
    "dependencies": {"direct": {"elm/core": "1.0.5", "elm/json": "1.1.3"}, "indirect": {}},
    "test-dependencies": {"direct": {}, "indirect": {}}
}
"#;

/// The packages of [`TEST_ELM_JSON`], as `author/project/version`.
pub const TEST_APP_DEPENDENCIES: [&str; 2] = ["elm/core/1.0.5", "elm/json/1.1.3"];

/// Runs every conformance test under `dir`, each through its [`test_phase`] (at most `cap`):
/// a single file becomes the `Main` module of a one-module application under
/// `$NUNI_CACHE/conformance/`; a directory test is used as it is. nuni and the oracle are
/// checked against each other and against the header.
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
    for case in test_cases(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let rel = case.path().strip_prefix(dir).expect("under dir").to_string_lossy().into_owned();
        let header = parse_header(&case.header_source()?).map_err(|e| format!("{rel}: {e}"))?;
        if header.rules.is_empty() || header.expect.is_none() {
            return Err(format!(
                "{rel}: a conformance test needs `-- nuni-test:` and `-- expect:` lines"
            ));
        }
        let through = test_phase(&header, cap);
        let project = match &case {
            TestCase::Dir(d) => d.clone(),
            TestCase::File(file) => {
                let src = std::fs::read(file).map_err(|e| format!("{rel}: {e}"))?;
                let project = oracle.root.join("conformance").join(rel.replace(['/', '.'], "_"));
                std::fs::create_dir_all(project.join("src")).map_err(|e| e.to_string())?;
                std::fs::write(project.join("elm.json"), TEST_ELM_JSON)
                    .map_err(|e| e.to_string())?;
                std::fs::write(project.join("src/Main.elm"), &src).map_err(|e| e.to_string())?;
                project
            }
        };
        let mut report = crate::run::run_project(oracle, &project, through, hooks)
            .map_err(|e| format!("{rel}: {e}"))?;
        if let Some(id) = &header.ledger {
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
            let module = nuni_driver::parse_file(case.header_source()?.into_bytes()).name;
            // A deviation in a later phase than this comparison reaches cannot show here (the
            // negative suite runs through Names): judged only where it is visible.
            // (Its rules' phase, uncapped: a types deviation that keeps the verdict.)
            let later = test_phase(&header, Phase::Main) > through
                || matches!(
                    header.expect.as_ref().map(Expect::record),
                    Some((_, Some(p))) if p > through
                );
            if later {
                // Not judged here: whatever the oracle could not compare (it crashes on the
                // deviations ledgered as crashes) is unjudged at this phase.
                let lines = std::mem::take(&mut report.not_comparable);
                report.unjudged.extend(lines);
            } else {
                judge_ledgered(&ledger, id, &from_root, &module, &header, &mut report)?;
            }
        }
        out.push(TestOutcome { name: rel, report });
    }
    Ok(out)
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
    let Some(want) = header.expect.as_ref().map(Expect::record) else {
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
        let header =
            parse_header(&case.header_source()?).map_err(|e| format!("{}: {e}", t.display()))?;
        for r in header.rules {
            match rules.get_mut(&r) {
                Some(n) => *n += 1,
                None => problems.push(format!("{} cites unknown rule {r}", t.display())),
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
        let cites = TestCase::File(path.clone())
            .header_source()
            .ok()
            .or_else(|| TestCase::Dir(path.clone()).header_source().ok())
            .and_then(|src| parse_header(&src).ok())
            .is_some_and(|h| h.ledger.as_deref() == Some(e.id.as_str()));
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
    fn parses_every_header_key() {
        let h = parse_header("-- nuni-test: lex.comment.nested, lex.x\n-- expect: reject types\n-- expect-type: f : t0 -> t0\n-- ledger: some-id\nmodule Main exposing (..)\n").unwrap();
        assert_eq!(h.rules, ["lex.comment.nested", "lex.x"]);
        assert_eq!(h.expect, Some(Expect::Reject(Phase::Types)));
        assert_eq!(h.types, [("f".to_owned(), "t0 -> t0".to_owned())]);
        assert_eq!(h.ledger.as_deref(), Some("some-id"));
    }

    #[test]
    fn rejects_unknown_keys_and_phases() {
        assert!(parse_header("-- expcet: accept\n").is_err());
        assert!(parse_header("-- expect: reject typos\n").is_err());
        assert!(parse_header("-- expect: maybe\n").is_err());
        assert_eq!(parse_header("-- expect: blocked\n").unwrap().expect, Some(Expect::Blocked));
        assert_eq!(
            parse_header("-- expect: project-error\n").unwrap().expect,
            Some(Expect::ProjectError)
        );
    }

    #[test]
    fn the_header_ends_at_the_first_other_line() {
        let h = parse_header(
            "-- expect: accept\nmodule Main exposing (..)\n-- expect: reject syntax\n",
        )
        .unwrap();
        assert_eq!(h.expect, Some(Expect::Accept));
    }

    fn ledgered(nuni: Verdict, oracle_line: Option<&str>) -> Result<crate::run::Report, String> {
        let ledger = crate::ledger::parse(
            "[[entry]]\nid = \"e\"\nkind = \"exclude\"\nversions = \"0.19.1\"\ndescription = \"d\"\ntest = \"t.elm\"\n",
        )
        .unwrap();
        let header = parse_header("-- expect: limit\n-- ledger: e\n").unwrap();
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
        let header = parse_header("-- expect: limit\n-- ledger: e\n").unwrap();
        let mut r = crate::run::Report::default();
        assert!(judge_ledgered(&ledger, "e", "t.elm", "Main", &header, &mut r).is_err());
        assert!(judge_ledgered(&ledger, "x", "t.elm", "Main", &header, &mut r).is_err());
    }

    #[test]
    fn a_test_is_compared_through_its_chapters_phase() {
        let h = |rules: &[&str], expect: Expect, types: bool| Header {
            rules: rules.iter().map(|r| r.to_string()).collect(),
            expect: Some(expect),
            types: if types { vec![("x".into(), "number0".into())] } else { vec![] },
            ..Header::default()
        };
        assert_eq!(
            test_phase(&h(&["grammar.decl.value"], Expect::Accept, false), Phase::Types),
            Phase::Syntax
        );
        assert_eq!(
            test_phase(&h(&["lex.a"], Expect::Reject(Phase::Names), false), Phase::Types),
            Phase::Names
        );
        assert_eq!(test_phase(&h(&["lex.a"], Expect::Accept, true), Phase::Types), Phase::Types);
        assert_eq!(
            test_phase(&h(&["types.x"], Expect::Accept, false), Phase::Syntax),
            Phase::Syntax
        );
    }

    #[test]
    fn finds_rule_ids_and_ignores_other_bold_text() {
        let md = "**[lex.a]** text **bold** and **[lex.b-c]**, not **[Not An Id]**.";
        assert_eq!(spec_rules(md), ["lex.a", "lex.b-c"]);
    }
}
