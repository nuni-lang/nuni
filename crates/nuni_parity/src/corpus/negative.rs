//! The syntax negative suite (milestone 2 plan, "Negative suite"): `nuni_parity negative check`.
//!
//! Three sources of cases, each judged by the oracle and compared with nuni through Syntax:
//!
//! - **elm-format's `tests/test-files`** at a pinned commit, each file a one-module application
//!   at its module's path (GLSL excluded). Many are old (0.16–0.18) syntax, so many are
//!   rejected.
//! - **The conformance tests** (hand-written, one per rule), through Syntax.
//! - **Corpus mutants**, fixed by `(seed, count)` per operator in `parity/negative.toml`: one
//!   module of a corpus package changed by deleting, duplicating or swapping a token, inserting
//!   one from the same file, re-indenting a line by 1–4 columns, splitting or joining lines, or
//!   inserting a comment between tokens. Each is one package build in a private home holding
//!   the member's solution, cached by content. **Sanity rule:** at least 15% of the mutants are
//!   rejected at Syntax by the oracle, or the suite is too tame to judge (exit 2).

use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_base::rng::SplitMix64;

use super::{Corpus, has_glsl_block, module_paths};
use crate::conformance::{TEST_APP_DEPENDENCIES, TEST_ELM_JSON};
use crate::oracle::{OracleVerdict, Variant, module_verdicts};
use crate::run::{Hooks, Report, compare_project};

/// A mutation operator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operator {
    /// Delete a token.
    Delete,
    /// Duplicate a token.
    Duplicate,
    /// Swap a token with the next one.
    Swap,
    /// Insert a token copied from elsewhere in the file.
    Insert,
    /// Move a line 1–4 columns left or right.
    Reindent,
    /// Split a line before a token, or join a line to the previous one.
    SplitJoin,
    /// Insert a comment between two tokens.
    Comment,
}

impl Operator {
    /// Every operator, in manifest order.
    pub const ALL: [Operator; 7] = [
        Operator::Delete,
        Operator::Duplicate,
        Operator::Swap,
        Operator::Insert,
        Operator::Reindent,
        Operator::SplitJoin,
        Operator::Comment,
    ];

    /// The manifest name.
    pub fn name(self) -> &'static str {
        match self {
            Operator::Delete => "delete",
            Operator::Duplicate => "duplicate",
            Operator::Swap => "swap",
            Operator::Insert => "insert",
            Operator::Reindent => "reindent",
            Operator::SplitJoin => "split-join",
            Operator::Comment => "comment",
        }
    }
}

/// One operator's share of the mutants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutantSpec {
    /// The operator.
    pub op: Operator,
    /// The seed of its random sequence.
    pub seed: u64,
    /// How many mutants it makes.
    pub count: usize,
}

/// `parity/negative.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// `(repo, commit)` of elm-format, whose `tests/test-files` join the suite.
    pub elm_format: Option<(String, String)>,
    /// The mutants.
    pub mutants: Vec<MutantSpec>,
}

/// The value of `name = …` in `line`: a quoted string or a bare word.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let at = line.find(&format!("{name} = "))? + name.len() + 3;
    let rest = &line[at..];
    match rest.strip_prefix('"') {
        Some(q) => q.split('"').next(),
        None => rest.split([',', ' ', '}']).next(),
    }
}

/// Parses the manifest: `elm_format = { repo = "…", commit = "…" }` and, inside
/// `mutants = [ … ]`, one `{ operator = "…", seed = N, count = N }` per line.
pub fn parse_spec(text: &str) -> Result<Spec, String> {
    let mut spec = Spec::default();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.starts_with("elm_format") {
            let (Some(repo), Some(commit)) = (field(line, "repo"), field(line, "commit")) else {
                return Err(format!("line {}: elm_format needs repo and commit", n + 1));
            };
            spec.elm_format = Some((repo.to_owned(), commit.to_owned()));
        } else if let Some(op) = field(line, "operator") {
            let op = Operator::ALL
                .into_iter()
                .find(|o| o.name() == op)
                .ok_or_else(|| format!("line {}: unknown operator {op:?}", n + 1))?;
            let num = |k: &str| -> Result<u64, String> {
                field(line, k)
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| format!("line {}: {k} must be a number", n + 1))
            };
            spec.mutants.push(MutantSpec { op, seed: num("seed")?, count: num("count")? as usize });
        }
    }
    Ok(spec)
}

/// Applies `op` once to `src` at a place `rng` picks, or `None` when the file offers none (or
/// the result equals the input).
pub fn mutate(src: &[u8], op: Operator, rng: &mut SplitMix64) -> Option<Vec<u8>> {
    let text = nuni_syntax::SourceText::new(src.to_vec()).ok()?;
    let toks = nuni_syntax::lex(&text, nuni_base::FileId(0)).tokens;
    let sig: &[u32] = &toks.sig;
    if sig.len() < 2 {
        return None;
    }
    let range = |t: u32| {
        let (s, e) = toks.range(t);
        (s as usize, e as usize)
    };
    let splice = |at: usize, cut: usize, put: &[u8]| -> Vec<u8> {
        let mut out = Vec::with_capacity(src.len() + put.len());
        out.extend_from_slice(&src[..at]);
        out.extend_from_slice(put);
        out.extend_from_slice(&src[cut..]);
        out
    };
    let k = rng.below(sig.len() - 1);
    let (s, e) = range(sig[k]);
    let out = match op {
        Operator::Delete => splice(s, e, b""),
        Operator::Duplicate => {
            let mut put = src[s..e].to_vec();
            put.push(b' ');
            splice(s, s, &put)
        }
        Operator::Swap => {
            let (s2, e2) = range(sig[k + 1]);
            let mut put = src[s2..e2].to_vec();
            put.extend_from_slice(&src[e..s2]);
            put.extend_from_slice(&src[s..e]);
            splice(s, e2, &put)
        }
        Operator::Insert => {
            let (os, oe) = range(sig[rng.below(sig.len())]);
            let mut put = src[os..oe].to_vec();
            put.push(b' ');
            splice(s, s, &put)
        }
        Operator::Reindent => {
            let line_start = src[..s].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
            let indent = src[line_start..].iter().take_while(|&&b| b == b' ').count();
            let by = 1 + rng.below(4);
            if rng.below(2) == 0 {
                splice(line_start, line_start, &b" ".repeat(by))
            } else if indent >= by {
                splice(line_start, line_start + by, b"")
            } else {
                return None;
            }
        }
        Operator::SplitJoin => {
            if rng.below(2) == 0 {
                // Split before the token, indented 0–8 columns.
                let mut put = b"\n".to_vec();
                put.extend(std::iter::repeat_n(b' ', rng.below(9)));
                splice(s, s, &put)
            } else {
                // Join the token's line to the previous one.
                let nl = src[..s].iter().rposition(|&b| b == b'\n')?;
                let indent_end = nl + 1 + src[nl + 1..].iter().take_while(|&&b| b == b' ').count();
                splice(nl, indent_end, b" ")
            }
        }
        Operator::Comment => {
            let put: &[u8] = if rng.below(2) == 0 { b"{- c -} " } else { b"-- c\n" };
            splice(s, s, put)
        }
    };
    (out != src).then_some(out)
}

/// The sanity rule's inputs: of the judged mutants, how many the oracle rejected at Syntax.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sanity {
    judged: usize,
    rejected: usize,
    share: f64,
}

impl Sanity {
    fn of(judged: &[bool]) -> Sanity {
        let rejected = judged.iter().filter(|&&r| r).count();
        Sanity {
            judged: judged.len(),
            rejected,
            share: 100.0 * rejected as f64 / judged.len().max(1) as f64,
        }
    }

    /// At least 15% rejected at Syntax (or no mutants at all).
    fn holds(&self) -> bool {
        self.judged == 0 || self.share >= 15.0
    }
}

/// `negative check`'s exit code: the harness rule, with a failed sanity rule counting as
/// "cannot judge" (2).
fn negative_exit_code(all: &crate::run::Tally, sanity: &Sanity) -> u8 {
    crate::run::exit_code(
        !all.mismatches.is_empty(),
        !all.not_comparable.is_empty() || !sanity.holds(),
    )
}

/// One case's comparison.
struct Case {
    id: String,
    report: Result<Report, String>,
    /// For a mutant: whether the oracle rejected its mutated module at Syntax.
    syntax_rejected: Option<bool>,
}

/// The module name a file's header gives (`module A.B exposing …`), if it gives one: the
/// first significant tokens, so comments anywhere in the header are skipped.
fn header_name(src: &[u8]) -> Option<String> {
    use nuni_syntax::TokenKind;
    let text = nuni_syntax::SourceText::new(src.to_vec()).ok()?;
    let lexed = nuni_syntax::lex(&text, nuni_base::FileId(0));
    let t = &lexed.tokens;
    let word = |i: usize| {
        t.sig.get(i).map(|&k| {
            let (s, e) = t.range(k);
            (t.kind[k as usize], &src[s as usize..e as usize])
        })
    };
    let mut i = 0;
    if matches!(word(0), Some((_, b"port" | b"effect"))) {
        i = 1;
    }
    match (word(i), word(i + 1)) {
        (
            Some((TokenKind::KwModule, _)),
            Some((TokenKind::UpperName | TokenKind::QualUpper, name)),
        ) => Some(String::from_utf8_lossy(name).into_owned()),
        _ => None,
    }
}

impl Corpus {
    /// The modules that the dependencies of [`TEST_ELM_JSON`] expose (from the oracle's home).
    fn app_dependency_modules(&self) -> Result<std::collections::BTreeSet<String>, String> {
        let home = self.oracle.ensure_elm_home().map_err(|e| e.to_string())?;
        let mut out = std::collections::BTreeSet::new();
        for pkg in TEST_APP_DEPENDENCIES {
            let path = home.join("0.19.1/packages").join(pkg).join("elm.json");
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            // `exposed-modules` is a list, or an object of labelled lists.
            let exposed = &json["exposed-modules"];
            let lists: Vec<&serde_json::Value> = match exposed.as_object() {
                Some(o) => o.values().collect(),
                None => vec![exposed],
            };
            for l in lists {
                out.extend(
                    l.as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|m| m.as_str().map(str::to_owned)),
                );
            }
        }
        Ok(out)
    }

    /// elm-format's test files as one-module applications under the cache, fetched once.
    fn elm_format_cases(&self, repo: &str, commit: &str) -> Result<Vec<PathBuf>, String> {
        let root = self.cache.join("negative/elm-format").join(commit);
        if !root.exists() {
            let zip =
                super::fetch::get(&format!("https://codeload.github.com/{repo}/zip/{commit}"))?;
            crate::oracle::stage_then_publish(&root, |stage| {
                let mut archive =
                    zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
                let mut n = 0;
                for i in 0..archive.len() {
                    let mut f = archive.by_index(i).map_err(|e| e.to_string())?;
                    let name = f.name().map_err(|e| e.to_string())?.into_owned();
                    let Some((_, rel)) = name.split_once("/tests/test-files/") else { continue };
                    if !rel.ends_with(".elm") || f.is_dir() {
                        continue;
                    }
                    let mut src = Vec::new();
                    std::io::Read::read_to_end(&mut f, &mut src).map_err(|e| e.to_string())?;
                    let module = header_name(&src).unwrap_or_else(|| "Main".to_owned());
                    let dir = stage.join(format!("{n:03}-{}", rel.replace(['/', '.'], "_")));
                    let path = dir.join("src").join(module.replace('.', "/") + ".elm");
                    std::fs::create_dir_all(path.parent().expect("a parent"))
                        .map_err(|e| e.to_string())?;
                    std::fs::write(dir.join("elm.json"), TEST_ELM_JSON)
                        .map_err(|e| e.to_string())?;
                    std::fs::write(&path, &src).map_err(|e| e.to_string())?;
                    n += 1;
                }
                Ok(())
            })?;
        }
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
            .map_err(|e| format!("{}: {e}", root.display()))?
            .flatten()
            .map(|e| e.path())
            .collect();
        dirs.sort();
        Ok(dirs)
    }

    /// `negative check`: the whole suite through Syntax, building what is not cached (at most
    /// `jobs` oracle builds at once). Returns the output and the exit code: 1 on any mismatch
    /// or nuni internal error, else 2 if anything was not comparable or the sanity rule fails,
    /// else 0.
    pub fn negative_check(
        &self,
        spec: &Spec,
        jobs: usize,
        hooks: &Hooks,
    ) -> Result<(String, u8), String> {
        let through = Phase::Syntax;
        let mut cases: Vec<(&str, Case)> = Vec::new();
        let skipped = || Err(crate::oracle::OracleError::Setup("types not needed".into()));

        // elm-format's files.
        let (mut glsl, mut shadowing) = (0, 0);
        if let Some((repo, commit)) = &spec.elm_format {
            let deps = self.app_dependency_modules()?;
            for dir in self.elm_format_cases(repo, commit)? {
                let id = dir.file_name().expect("a name").to_string_lossy().into_owned();
                let modules = module_paths(&dir)?;
                let src = std::fs::read(dir.join(&modules[0])).map_err(|e| e.to_string())?;
                if has_glsl_block(&src) {
                    glsl += 1;
                    continue;
                }
                // Elm 0.19.1 builds a module named like one of a dependency's (elm/core's
                // `Basics`) from the dependency, without parsing the file; nuni loads no
                // dependencies until milestone 3, so such a case is not comparable yet.
                let name = modules[0]
                    .trim_start_matches("src/")
                    .trim_end_matches(".elm")
                    .replace('/', ".");
                if deps.contains(&name) {
                    shadowing += 1;
                    continue;
                }
                let packages = self.oracle.ensure_elm_home().map_err(|e| e.to_string())?;
                let packages = packages.join("0.19.1/packages");
                let pkgs = nuni_elm_project::Packages { root: &packages, solution: None };
                let report = nuni_elm_project::load_with(&dir, &pkgs)
                    .map_err(|e| e.to_string())
                    .and_then(|(p, _)| {
                        let o = self.oracle.run(&dir, Variant::Pristine, &modules);
                        compare_project(&p, &id, o, skipped(), through, hooks, None)
                            .map_err(|e| e.to_string())
                    });
                cases.push(("elm-format", Case { id, report, syntax_rejected: None }));
            }
        }

        // The conformance tests.
        let conformance = self.repo.join("tests/conformance");
        for t in crate::conformance::run_all(&self.oracle, &conformance, through, hooks)? {
            cases.push((
                "conformance",
                Case { id: t.name, report: Ok(t.report), syntax_rejected: None },
            ));
        }

        // The mutants.
        let m = self.load()?;
        let members: Vec<_> = self
            .members()?
            .into_iter()
            .filter(|x| x.key.contains('@') && x.outcome.is_some() && x.modules.len() <= 30)
            .filter_map(|x| {
                let clean: Vec<String> = x.syntax_clean().into_iter().cloned().collect();
                (!clean.is_empty()).then_some((x, clean))
            })
            .collect();
        if members.is_empty() && !spec.mutants.is_empty() {
            return Err("no built corpus package to mutate (run `corpus build`)".into());
        }
        let mut planned = Vec::new();
        for ms in &spec.mutants {
            let mut rng = SplitMix64::new(ms.seed);
            for i in 0..ms.count {
                let mutant = (0..1000).find_map(|_| {
                    let (member, clean) = &members[rng.below(members.len())];
                    let path = &clean[rng.below(clean.len())];
                    let src = std::fs::read(member.dir.join(path)).ok()?;
                    mutate(&src, ms.op, &mut rng).map(|b| (member, path.clone(), b))
                });
                let (member, path, bytes) = mutant.ok_or("no mutable module found")?;
                let id = format!("{}-{}-{i}", ms.op.name(), ms.seed);
                // One directory per (member, mutant): a mutant ID can draw another member when
                // the corpus changes, and the old member's files must not be read with the
                // new one's (Elm builds only the modules it is given; nuni reads `src/`).
                let dir = self
                    .cache
                    .join("negative/mutants")
                    .join(member.key.replace(['/', '@'], "_"))
                    .join(&id);
                for p in member.modules.iter().map(String::as_str).chain(["elm.json"]) {
                    let to = dir.join(p);
                    let want = if p == path {
                        bytes.clone()
                    } else {
                        std::fs::read(member.dir.join(p)).map_err(|e| e.to_string())?
                    };
                    if std::fs::read(&to).ok().as_ref() != Some(&want) {
                        super::fetch::write_atomic(&to, &want)?;
                    }
                }
                planned.push((id, member, path, dir));
            }
        }
        let mut outcomes = std::collections::BTreeMap::new();
        if !planned.is_empty() {
            // Fail once, early, when there is no snapshot to write `registry.dat` from.
            self.registry_dat(&m)?;
            let mut built = 0usize;
            super::parallel(
                &planned,
                jobs,
                |(id, member, _, dir)| {
                    let e = &m.packages[&member.key];
                    self.run_staged(&m, id, e, dir, &member.modules)
                },
                |(id, ..), r| {
                    built += 1;
                    if built % 100 == 0 {
                        eprintln!("judged {built} of {} mutants", planned.len());
                    }
                    outcomes.insert(id.clone(), r);
                },
            );
        }
        for (id, member, path, dir) in &planned {
            let outcome = outcomes.remove(id).expect("every mutant was judged");
            let name =
                nuni_elm_project::module_name(Path::new(path.strip_prefix("src/").unwrap_or(path)))
                    .unwrap_or_default();
            let syntax_rejected = outcome.as_ref().ok().map(|o| {
                module_verdicts(o, std::slice::from_ref(&name))
                    .iter()
                    .any(|(_, v)| matches!(v, OracleVerdict::Reject(Phase::Syntax, _)))
            });
            let src = self.cache.join("src");
            let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&member.solution) };
            let report = nuni_elm_project::load_with(dir, &pkgs)
                .map_err(|e| e.to_string())
                .and_then(|(p, _)| {
                    compare_project(&p, id, outcome, skipped(), through, hooks, None)
                        .map_err(|e| e.to_string())
                });
            cases.push(("mutants", Case { id: id.clone(), report, syntax_rejected }));
        }

        // The report.
        let judged: Vec<bool> = cases.iter().filter_map(|(_, c)| c.syntax_rejected).collect();
        const SOURCES: [&str; 3] = ["elm-format", "conformance", "mutants"];
        let mut tallies: [crate::run::Tally; 3] = Default::default();
        for (source, c) in cases {
            let k = SOURCES.iter().position(|&s| s == source).expect("a known source");
            tallies[k].absorb(&c.id, c.report);
        }
        let (mut out, mut lines, mut all) =
            (String::new(), String::new(), crate::run::Tally::default());
        for (source, t) in SOURCES.iter().zip(tallies) {
            out.push_str(&t.listing());
            lines.push_str(&format!(
                "  {source}: {} cases, {} modules match, {} mismatches, {} not compared\n",
                t.cases,
                t.matched,
                t.mismatches.len(),
                t.not_comparable.len()
            ));
            all.mismatches.extend(t.mismatches);
            all.not_comparable.extend(t.not_comparable);
        }
        let sanity = Sanity::of(&judged);
        out.push_str(&format!(
            "negative check through syntax: {} mismatches, {} not compared\n",
            all.mismatches.len(),
            all.not_comparable.len()
        ));
        out.push_str(&lines);
        if glsl > 0 {
            out.push_str(&format!("  excluded glsl: {glsl}\n"));
        }
        if shadowing > 0 {
            out.push_str(&format!(
                "  excluded, named like a dependency's module (milestone 3): {shadowing}\n"
            ));
        }
        out.push_str(&format!(
            "  sanity: the oracle rejects {} of {} mutants at Syntax ({:.1}%; at least 15% needed)\n",
            sanity.rejected, sanity.judged, sanity.share
        ));
        Ok((out, negative_exit_code(&all, &sanity)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_parses() {
        let spec = parse_spec(
            "# x\nelm_format = { repo = \"avh4/elm-format\", commit = \"abc\" }\nmutants = [\n  { operator = \"delete\", seed = 1, count = 3 },\n  { operator = \"split-join\", seed = 6, count = 2 },\n]\n",
        )
        .unwrap();
        assert_eq!(spec.elm_format, Some(("avh4/elm-format".into(), "abc".into())));
        assert_eq!(
            spec.mutants,
            [
                MutantSpec { op: Operator::Delete, seed: 1, count: 3 },
                MutantSpec { op: Operator::SplitJoin, seed: 6, count: 2 },
            ]
        );
        assert!(parse_spec("{ operator = \"bogus\", seed = 1, count = 1 }").is_err());
    }

    #[test]
    fn each_operator_changes_the_file_as_named() {
        let src = b"module M exposing (..)\n\n\nx =\n    f a b\n";
        let count = |b: &[u8], c: u8| b.iter().filter(|&&x| x == c).count();
        for op in Operator::ALL {
            let mut rng = SplitMix64::new(7);
            let out = (0..50).find_map(|_| mutate(src, op, &mut rng)).expect("a mutant");
            assert_ne!(out, src, "{op:?}");
            match op {
                Operator::Delete => assert!(out.len() < src.len()),
                Operator::Duplicate | Operator::Insert => assert!(out.len() > src.len()),
                Operator::Swap => assert_eq!(out.len(), src.len()),
                Operator::Reindent => assert_eq!(count(&out, b'\n'), count(src, b'\n')),
                Operator::SplitJoin => assert_ne!(count(&out, b'\n'), count(src, b'\n')),
                Operator::Comment => assert!(out.windows(2).any(|w| w == b"--" || w == b"{-")),
            }
        }
    }

    #[test]
    fn the_exit_code_covers_mismatches_not_comparable_cases_and_the_sanity_rule() {
        use crate::run::{Report, Tally};
        let rejecting =
            |n: usize, of: usize| Sanity::of(&(0..of).map(|i| i < n).collect::<Vec<_>>());
        let ok = Tally::default();
        assert_eq!(negative_exit_code(&ok, &rejecting(150, 1000)), 0);
        assert_eq!(negative_exit_code(&ok, &rejecting(149, 1000)), 2, "14.9% is too tame");
        assert_eq!(negative_exit_code(&ok, &rejecting(0, 0)), 0, "no mutants");
        let mut nc = Tally::default();
        nc.absorb("x", Err("cannot load".into()));
        assert_eq!(nc.not_comparable, ["x: cannot load"]);
        assert_eq!(negative_exit_code(&nc, &rejecting(500, 1000)), 2);
        let mut bad = Tally::default();
        bad.absorb(
            "y",
            Ok(Report {
                mismatches: vec!["M: oracle accept, nuni reject".into()],
                ..Report::default()
            }),
        );
        assert_eq!(bad.listing(), "MISMATCH y M: oracle accept, nuni reject\n");
        assert_eq!(negative_exit_code(&bad, &rejecting(149, 1000)), 1, "a mismatch wins");
    }

    #[test]
    fn header_names_are_read_like_elm_paths() {
        assert_eq!(header_name(b"module A.B exposing (..)"), Some("A.B".into()));
        assert_eq!(header_name(b"port module P exposing (..)"), Some("P".into()));
        assert_eq!(header_name(b"x = 1"), None);
        assert_eq!(header_name(b"module a exposing (..)"), None);
        assert_eq!(header_name(b"module {- A -} B.C exposing (..)"), Some("B.C".into()));
        assert_eq!(header_name(b"-- x\nmodule\n  -- y\n  D exposing (..)"), Some("D".into()));
    }
}
