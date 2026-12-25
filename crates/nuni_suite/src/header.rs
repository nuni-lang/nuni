//! Test headers (architecture: Data formats, "Conformance tests"): one block of comment lines
//! at the top of a module, stating what nuni must answer for it.
//!
//! ```text
//! -- nuni-test: <rule-id>[, <rule-id>]*                (conformance tests only)
//! -- expect: accept | reject <phase> | blocked | project-error | limit
//! -- expect-type: <def> : <normalized type>          (zero or more)
//! -- expect-resolved: <def> = <resolution digest>     (zero or more)
//! -- expect-region: <line>:<col>-<line>:<col>         (zero or one: the first error)
//! -- ledger: <id>                                     (when the oracle disagrees)
//! -- regress: <ref>                                   (zero or more: the bug it reproduces)
//! -- blessed: <decision>                              (on a header `bless` changed)
//! -- origin: nuni                                     (a test of a feature Elm lacks)
//! ```
//!
//! A block starts at a module's first line when that line is `-- nuni-test:` or `-- expect:`,
//! and runs over the following `-- <key>:` lines; any other leading comment (`-- Note: …`) is
//! ordinary source. Every module of a test may carry one. The block is removed before the
//! module is compiled, so editing a header never changes the compiled input, and
//! `expect-region` counts lines from the first line after it.

use std::fmt;
use std::path::{Path, PathBuf};

use nuni_base::Phase;

/// What a module is expected to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

impl fmt::Display for Expect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expect::Accept => f.write_str("accept"),
            Expect::Reject(p) => write!(f, "reject {}", p.as_str()),
            Expect::Blocked => f.write_str("blocked"),
            Expect::ProjectError => f.write_str("project-error"),
            Expect::Limit => f.write_str("limit"),
        }
    }
}

/// A source region, Elm's 1-based `[line, column]` at each end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Region {
    /// Where it starts.
    pub start: [u32; 2],
    /// Where it ends.
    pub end: [u32; 2],
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ([a, b], [c, d]) = (self.start, self.end);
        write!(f, "{a}:{b}-{c}:{d}")
    }
}

impl Region {
    fn parse(s: &str) -> Option<Region> {
        let (a, b) = s.split_once('-')?;
        let pos = |p: &str| -> Option<[u32; 2]> {
            let (l, c) = p.trim().split_once(':')?;
            Some([l.parse().ok()?, c.parse().ok()?])
        };
        Some(Region { start: pos(a)?, end: pos(b)? })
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
    /// Expected resolution digests: `(definition, digest)`, compared with the digest's
    /// surrounding whitespace removed (a definition that refers to nothing has ` ; `).
    pub resolved: Vec<(String, String)>,
    /// The expected first error's region.
    pub region: Option<Region>,
    /// A ledger entry that explains an oracle disagreement.
    pub ledger: Option<String>,
    /// The bugs the test reproduces (`M4-CP8-R2-B1`, a ledger id, a commit hash).
    pub regress: Vec<String>,
    /// The decision that changed a frozen answer (`bless`).
    pub blessed: Option<String>,
    /// `-- origin: nuni`: a test of a feature Elm lacks, written rather than frozen.
    pub origin_nuni: bool,
}

/// The length in bytes of the header block at the start of `text` (0 when there is none).
pub fn block_len(text: &str) -> usize {
    if !(text.starts_with("-- nuni-test:") || text.starts_with("-- expect:")) {
        return 0;
    }
    let mut len = 0;
    for line in text.split_inclusive('\n') {
        let is_key =
            line.strip_prefix("-- ").and_then(|r| r.split_once(':')).is_some_and(|(k, _)| {
                !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
            });
        if !is_key {
            break;
        }
        len += line.len();
    }
    len
}

/// The module text with its header block removed: what both sides compile.
pub fn strip(text: &str) -> &str {
    &text[block_len(text)..]
}

/// Parses the header block at the start of `text` (an empty header when there is none).
/// Unknown keys are errors, so typos never pass silently.
pub fn parse(text: &str) -> Result<Header, String> {
    let mut h = Header::default();
    let mut seen: Vec<&str> = Vec::new();
    for (n, line) in text[..block_len(text)].lines().enumerate() {
        let (key, value) = line[3..].split_once(':').expect("a key line");
        let value = value.trim();
        let at = |e: String| format!("header line {}: {e}", n + 1);
        // These say one thing each: a second line would silently win.
        if matches!(key, "expect" | "expect-region" | "ledger" | "blessed" | "origin") {
            if seen.contains(&key) {
                return Err(at(format!("a second `{key}` line")));
            }
            seen.push(key);
        }
        match key {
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
            "expect-region" => {
                h.region =
                    Some(Region::parse(value).ok_or_else(|| {
                        at(format!("expect-region needs l:c-l:c, not {value:?}"))
                    })?);
            }
            "ledger" => h.ledger = Some(value.to_owned()),
            "regress" => h.regress.push(value.to_owned()),
            "blessed" => h.blessed = Some(value.to_owned()),
            "origin" if value == "nuni" => h.origin_nuni = true,
            other => return Err(at(format!("unknown header key {other:?}"))),
        }
    }
    Ok(h)
}

/// One test: a single `.nuni` file (the `Main` module of a one-module application with
/// [`TEST_ELM_JSON`]), or a directory with its own `elm.json` (an application or a package).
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
}

/// Every header of a test, read from its files (not loaded): the file of a single-file test,
/// each `.nuni` file of a directory test, in path order.
pub fn case_headers(case: &TestCase) -> Result<Vec<(PathBuf, Header)>, String> {
    let mut files = Vec::new();
    match case {
        TestCase::File(f) => files.push(f.clone()),
        TestCase::Dir(d) => {
            collect_elm(d, &mut files).map_err(|e| format!("{}: {e}", d.display()))?
        }
    }
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        if block_len(&text) > 0 {
            let h = parse(&text).map_err(|e| format!("{}: {e}", f.display()))?;
            out.push((f, h));
        }
    }
    Ok(out)
}

fn collect_elm(d: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(d)? {
        let p = e?.path();
        if p.is_dir() {
            collect_elm(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "nuni") {
            out.push(p);
        }
    }
    Ok(())
}

/// All tests under `dir`, in path order: directories with an `elm.json` are one test each;
/// other `.nuni` files are single-file tests.
pub fn test_cases(dir: &Path) -> std::io::Result<Vec<TestCase>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if d != dir && d.join("elm.json").exists() {
            out.push(TestCase::Dir(d));
            continue;
        }
        for e in std::fs::read_dir(&d)? {
            let e = e?;
            // A hidden entry (a killed `bank` run's staging directory) is no test.
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "nuni") {
                out.push(TestCase::File(p));
            }
        }
    }
    out.sort_by(|a, b| a.path().cmp(b.path()));
    Ok(out)
}

/// The phase a test is compared through (plan M2-D4), from all its modules' headers: the last
/// phase its cited rules' spec chapters cover (lexical structure, layout and grammar are
/// Syntax; a test citing none, `cap`), its expected rejections' phases, Names when it states
/// digests and Types when it states types; never beyond `cap`.
pub fn test_phase<'h>(headers: impl IntoIterator<Item = &'h Header>, cap: Phase) -> Phase {
    let chapter = |rule: &str| match rule.split('.').next().unwrap_or("") {
        "lex" | "layout" | "grammar" | "limits" => Phase::Syntax,
        "modules" | "imports" => Phase::Imports,
        "names" => Phase::Names,
        "patterns" => Phase::Patterns,
        "main" => Phase::Main,
        _ => Phase::Types,
    };
    let mut rules = None;
    let mut phase = Phase::Syntax;
    for h in headers {
        if let Some(r) = h.rules.iter().map(|r| chapter(r)).max() {
            rules = Some(rules.map_or(r, |p: Phase| p.max(r)));
        }
        match h.expect {
            Some(Expect::Reject(p)) => phase = phase.max(p),
            // Elm decides both from the import graph.
            Some(Expect::Blocked | Expect::ProjectError) => phase = phase.max(Phase::Imports),
            _ => {}
        }
        if !h.resolved.is_empty() {
            phase = phase.max(Phase::Names);
        }
        if !h.types.is_empty() {
            phase = phase.max(Phase::Types);
        }
    }
    // A test citing no rule (the bank) is checked through `cap` (plan M5, harness).
    phase.max(rules.unwrap_or(cap)).min(cap)
}

/// The `elm.json` of a one-module test application: elm/core and elm/json, the prelude.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_header_key() {
        let h = parse("-- nuni-test: lex.comment.nested, lex.x\n-- expect: reject types\n-- expect-type: f : t0 -> t0\n-- expect-resolved: f = abc\n-- expect-region: 3:1-3:4\n-- ledger: some-id\n-- regress: M4-CP8-R2-B1\n-- regress: 0a87c2e\n-- blessed: none\n-- origin: nuni\nmodule Main exposing (..)\n").unwrap();
        assert_eq!(h.rules, ["lex.comment.nested", "lex.x"]);
        assert_eq!(h.expect, Some(Expect::Reject(Phase::Types)));
        assert_eq!(h.types, [("f".to_owned(), "t0 -> t0".to_owned())]);
        assert_eq!(h.resolved, [("f".to_owned(), "abc".to_owned())]);
        assert_eq!(h.region, Some(Region { start: [3, 1], end: [3, 4] }));
        assert_eq!(h.ledger.as_deref(), Some("some-id"));
        assert_eq!(h.regress, ["M4-CP8-R2-B1", "0a87c2e"]);
        assert_eq!(h.blessed.as_deref(), Some("none"));
        assert!(h.origin_nuni);
        assert_eq!(h.region.unwrap().to_string(), "3:1-3:4");
    }

    #[test]
    fn rejects_unknown_keys_and_bad_values() {
        assert!(parse("-- expect: accept\n-- expcet: accept\n").is_err());
        assert!(parse("-- expect: reject typos\n").is_err());
        assert!(parse("-- expect: maybe\n").is_err());
        assert!(parse("-- expect: accept\n-- expect-region: 3:1\n").is_err());
        assert!(parse("-- expect: accept\n-- origin: elm\n").is_err());
        assert!(parse("-- expect: accept\n-- expect: accept\n").is_err());
        assert!(
            parse("-- expect: accept\n-- expect-region: 1:1-1:2\n-- expect-region: 1:1-1:2\n")
                .is_err()
        );
        assert_eq!(parse("-- expect: blocked\n").unwrap().expect, Some(Expect::Blocked));
        assert_eq!(parse("-- expect: project-error\n").unwrap().expect, Some(Expect::ProjectError));
    }

    #[test]
    fn the_block_is_the_leading_key_lines_only() {
        let text = "-- expect: accept\n-- regress: x\nmodule Main exposing (..)\n-- expect: reject syntax\n";
        assert_eq!(parse(text).unwrap().expect, Some(Expect::Accept));
        assert_eq!(strip(text), "module Main exposing (..)\n-- expect: reject syntax\n");
        // A leading comment that is not a header stays source.
        assert_eq!(block_len("-- Note: x\n-- expect: accept\n"), 0);
        assert_eq!(parse("-- Note: x\n").unwrap(), Header::default());
        // A key line without a newline at the end of the file is part of the block.
        assert_eq!(strip("-- expect: accept"), "");
        // A comment that is not a key line ends the block.
        assert_eq!(strip("-- expect: accept\n-- a note\nx"), "-- a note\nx");
    }

    #[test]
    fn a_test_is_compared_through_its_chapters_phase() {
        let h = |rules: &[&str], expect: Expect, types: bool| Header {
            rules: rules.iter().map(|r| r.to_string()).collect(),
            expect: Some(expect),
            types: if types { vec![("x".into(), "t0".into())] } else { vec![] },
            ..Header::default()
        };
        let one = |h: Header, cap| test_phase([&h], cap);
        assert_eq!(
            one(h(&["grammar.decl.value"], Expect::Accept, false), Phase::Types),
            Phase::Syntax
        );
        assert_eq!(
            one(h(&["lex.a"], Expect::Reject(Phase::Names), false), Phase::Types),
            Phase::Names
        );
        assert_eq!(one(h(&["lex.a"], Expect::Accept, true), Phase::Types), Phase::Types);
        assert_eq!(one(h(&["types.x"], Expect::Accept, false), Phase::Syntax), Phase::Syntax);
        // Another module's header raises the phase; a module citing no rules does not.
        let main = h(&["grammar.decl.value"], Expect::Accept, false);
        let other = Header { expect: Some(Expect::Reject(Phase::Names)), ..Header::default() };
        assert_eq!(test_phase([&main, &other], Phase::Types), Phase::Names);
        let quiet = Header { expect: Some(Expect::Accept), ..Header::default() };
        assert_eq!(test_phase([&main, &quiet], Phase::Types), Phase::Syntax);
        assert_eq!(test_phase([&quiet], Phase::Types), Phase::Types);
        // A test citing no rule (the bank) is checked through the cap.
        assert_eq!(test_phase([&quiet], Phase::Main), Phase::Main);
    }
}
