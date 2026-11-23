//! Conformance-test headers (architecture: Data formats, "Conformance tests").
//!
//! A test file (or a test directory's `Main.elm`) starts with header comment lines:
//!
//! ```text
//! -- nuni-test: <rule-id>[, <rule-id>]*
//! -- expect: accept | reject <phase>
//! -- expect-type: <def> : <normalized type>          (zero or more)
//! -- expect-resolved: <def> = <resolution digest>     (zero or more)
//! -- ledger: <id>                                     (when the oracle disagrees)
//! ```
//!
//! Header lines are leading `--` comments; the header ends at the first other line.

use nuni_base::Phase;

/// What a test expects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Expect {
    /// The module is accepted.
    Accept,
    /// The module is rejected in this phase.
    Reject(Phase),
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
    }

    #[test]
    fn the_header_ends_at_the_first_other_line() {
        let h = parse_header(
            "-- expect: accept\nmodule Main exposing (..)\n-- expect: reject syntax\n",
        )
        .unwrap();
        assert_eq!(h.expect, Some(Expect::Accept));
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

/// All conformance tests (`*.elm` under `dir`), in path order.
pub fn test_files(dir: &std::path::Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "elm") {
                out.push(p);
            }
        }
    }
    out.sort();
    Ok(out)
}

const TEST_ELM_JSON: &str = r#"{
    "type": "application",
    "source-directories": ["src"],
    "elm-version": "0.19.1",
    "dependencies": {"direct": {"elm/core": "1.0.5", "elm/json": "1.1.3"}, "indirect": {}},
    "test-dependencies": {"direct": {}, "indirect": {}}
}
"#;

/// Runs every single-file conformance test under `dir`: each file becomes the `Main` module of
/// a one-module application under `$NUNI_CACHE/conformance/`, checked by nuni and the oracle
/// against each other and against its header.
pub fn run_all(
    oracle: &crate::oracle::Oracle,
    dir: &std::path::Path,
    through: nuni_base::Phase,
) -> Result<Vec<TestOutcome>, String> {
    let mut out = Vec::new();
    for file in test_files(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let rel = file.strip_prefix(dir).expect("under dir").to_string_lossy().into_owned();
        let src = std::fs::read(&file).map_err(|e| format!("{rel}: {e}"))?;
        let header =
            parse_header(&String::from_utf8_lossy(&src)).map_err(|e| format!("{rel}: {e}"))?;
        if header.rules.is_empty() || header.expect.is_none() {
            return Err(format!(
                "{rel}: a conformance test needs `-- nuni-test:` and `-- expect:` lines"
            ));
        }
        let project = oracle.root.join("conformance").join(rel.replace(['/', '.'], "_"));
        std::fs::create_dir_all(project.join("src")).map_err(|e| e.to_string())?;
        std::fs::write(project.join("elm.json"), TEST_ELM_JSON).map_err(|e| e.to_string())?;
        std::fs::write(project.join("src/Main.elm"), &src).map_err(|e| e.to_string())?;
        let report =
            crate::run::run_project(oracle, &project, through, &crate::run::Hooks::default())
                .map_err(|e| format!("{rel}: {e}"))?;
        out.push(TestOutcome { name: rel, report });
    }
    Ok(out)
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
pub fn spec_coverage(
    spec_dir: &std::path::Path,
    tests_dir: &std::path::Path,
) -> Result<Vec<String>, String> {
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
    for t in test_files(tests_dir).map_err(|e| e.to_string())? {
        let header = parse_header(&std::fs::read_to_string(&t).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{}: {e}", t.display()))?;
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
    Ok(problems)
}

#[cfg(test)]
mod coverage_tests {
    use super::spec_rules;

    #[test]
    fn finds_rule_ids_and_ignores_other_bold_text() {
        let md = "**[lex.a]** text **bold** and **[lex.b-c]**, not **[Not An Id]**.";
        assert_eq!(spec_rules(md), ["lex.a", "lex.b-c"]);
    }
}
