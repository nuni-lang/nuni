//! The negative suite (milestone 2 to 5 plans, "Negative suite"): `nuni_parity negative
//! check`.
//!
//! Three sources of cases, each judged by the oracle and compared with nuni through
//! `CHECKED_THROUGH` (verdicts: Gate A; Gate B runs on the corpus, which has typed builds):
//!
//! - **elm-format's `tests/test-files`** at a pinned commit, each file a one-module application
//!   at its module's path (GLSL excluded). Many are old (0.16–0.18) syntax, so many are
//!   rejected.
//! - **The conformance tests** (hand-written, one per rule).
//! - **Corpus mutants**, fixed by `(seed, count)` per operator in `parity/negative.toml`, in
//!   four strata. Syntax: deleting, duplicating or swapping a token, inserting one from the
//!   same file, re-indenting a line by 1–4 columns, splitting or joining lines, or inserting a
//!   comment between tokens. Names: renaming a name, swapping a name's case, dropping an import
//!   or an exposed entry, repeating a definition. Types: swapping two arguments of a call,
//!   changing a literal's kind, dropping a record expression's field, wrapping an argument in
//!   a list, dropping a constructor application's last argument. Patterns: dropping a `case`
//!   branch, narrowing a branch of anything to one constructor, repeating a branch, inserting
//!   a branch earlier ones cover. Each is one package build in a
//!   private home holding the member's solution, cached by content. **Sanity rule:** in each
//!   stratum, the oracle rejects at least 15% of the mutants in its phases (Syntax; Imports or
//!   Names; Types; Patterns), or the suite is too tame to judge (exit 2).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_base::rng::SplitMix64;

use super::{Corpus, has_glsl_block, module_paths};
use crate::oracle::{OracleVerdict, Variant, module_verdicts};
use crate::run::{Hooks, Report};
use nuni_suite::header::TEST_ELM_JSON;
use nuni_suite::mutate::{Operator, Stratum, mutate};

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

impl Corpus {
    /// The corpus members mutants are drawn from, each with its syntax-clean modules: built
    /// packages of at most 30 modules.
    pub fn mutable_members(&self) -> Result<Vec<(super::Member, Vec<String>)>, String> {
        Ok(self
            .members()?
            .into_iter()
            .filter(|x| x.key.contains('@') && x.outcome.is_some() && x.modules.len() <= 30)
            .filter_map(|x| {
                let clean: Vec<String> = x.syntax_clean().into_iter().cloned().collect();
                (!clean.is_empty()).then_some((x, clean))
            })
            .collect())
    }
}

/// The mutants of one `negative.toml` line, in order: for each, a member and module drawn by
/// the line's seed (up to 1,000 draws until one mutates) and the mutated bytes.
pub fn mutants<'m>(
    members: &'m [(super::Member, Vec<String>)],
    ms: &MutantSpec,
) -> impl Iterator<Item = Result<(&'m super::Member, String, Vec<u8>), String>> + use<'m> {
    let mut rng = SplitMix64::new(ms.seed);
    let op = ms.op;
    (0..ms.count).map(move |_| {
        (0..1000)
            .find_map(|_| {
                let (member, clean) = &members[rng.below(members.len())];
                let path = &clean[rng.below(clean.len())];
                let src = std::fs::read(member.dir.join(path)).ok()?;
                mutate(&src, op, &mut rng).map(|b| (member, path.clone(), b))
            })
            .ok_or_else(|| "no mutable module found".to_owned())
    })
}

/// The mutant manifest (plan E1): one digest per generated mutant of `parity/negative.toml`,
/// so a change to the operators, the generator or the corpus cannot swap the suite unseen.
pub const MUTANT_MANIFEST: &str = "parity/mutants.toml";

/// One generated mutant of a spec.
pub struct Generated<'m> {
    /// Its spec line.
    pub line: &'m MutantSpec,
    /// `operator-seed-index`.
    pub id: String,
    /// The member, the module's path and the mutated bytes, or why the generator found none.
    pub drawn: Result<(&'m super::Member, String, Vec<u8>), String>,
}

/// Every mutant of `spec`, in order; an error when there are mutants to make and no member to
/// draw them from.
pub fn suite_mutants<'m>(
    members: &'m [(super::Member, Vec<String>)],
    spec: &'m Spec,
) -> Result<Vec<Generated<'m>>, String> {
    if members.is_empty() && !spec.mutants.is_empty() {
        return Err("no built corpus package to mutate (run `corpus build`)".into());
    }
    let mut out = Vec::new();
    for line in &spec.mutants {
        for (i, drawn) in mutants(members, line).enumerate() {
            out.push(Generated {
                line,
                id: format!("{}-{}-{i}", line.op.name(), line.seed),
                drawn,
            });
        }
    }
    Ok(out)
}

/// A mutant's digest: SHA-256 over its member's key, the module's path and the bytes, so the
/// same bytes drawn from another member (another project to the oracle) differ.
fn mutant_digest(member: &str, path: &str, bytes: &[u8]) -> String {
    let mut all = Vec::with_capacity(member.len() + path.len() + bytes.len() + 2);
    for part in [member.as_bytes(), path.as_bytes(), bytes] {
        all.extend_from_slice(part);
        all.push(0);
    }
    crate::oracle::sha256_hex(&all)
}

/// The manifest's text for `generated` (a mutant the generator found none for has no digest
/// and cannot be pinned).
pub fn render_mutant_manifest(generated: &[Generated<'_>]) -> Result<String, String> {
    let mut out = String::from(
        "# The negative suite's mutants, pinned (plan E1): `negative check --record-mutants`\n\
         # rewrites it; `negative check` stops on any difference.\n",
    );
    for Generated { id, drawn, .. } in generated {
        let (member, path, bytes) = drawn.as_ref().map_err(|e| format!("{id}: {e}"))?;
        out.push_str(&format!("{id} = {}\n", mutant_digest(&member.key, path, bytes)));
    }
    Ok(out)
}

/// Checks `generated` against the committed manifest, both ways: a missing manifest, a mutant
/// it lacks or has more of, another digest, or one the generator now finds none for is an
/// error naming the first.
pub fn check_mutant_manifest(repo: &Path, generated: &[Generated<'_>]) -> Result<(), String> {
    let path = repo.join(MUTANT_MANIFEST);
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!("{}: {e} (`negative check --record-mutants` writes it)", path.display())
    })?;
    let mut want: BTreeMap<&str, &str> = BTreeMap::new();
    for l in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let (k, v) =
            l.split_once(" = ").ok_or_else(|| format!("{MUTANT_MANIFEST}: bad line {l:?}"))?;
        if want.insert(k, v).is_some() {
            return Err(format!("{MUTANT_MANIFEST}: {k} is pinned twice"));
        }
    }
    let stop = |why: String| {
        Err(format!(
            "{MUTANT_MANIFEST}: {why} (a changed mutant set is a stated change: `--record-mutants`)"
        ))
    };
    for Generated { id, drawn, .. } in generated {
        let Some(digest) = want.remove(id.as_str()) else {
            return stop(format!("mutant {id} is not pinned"));
        };
        match drawn {
            Err(e) => return stop(format!("mutant {id}: {e}")),
            Ok((member, path, bytes)) if mutant_digest(&member.key, path, bytes) != digest => {
                return stop(format!("mutant {id} ({} {path}) differs", member.key));
            }
            Ok(_) => {}
        }
    }
    if let Some(id) = want.keys().next() {
        return stop(format!("mutant {id} is pinned but no longer generated"));
    }
    Ok(())
}

/// The sanity rule's inputs: of a stratum's judged mutants, how many the oracle rejected in
/// its phases.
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

    /// At least 15% rejected in the stratum's phases (or no mutants at all).
    fn holds(&self) -> bool {
        self.judged == 0 || self.share >= 15.0
    }
}

/// `negative check`'s exit code: the harness rule, with a failed sanity rule counting as
/// "cannot judge" (2).
fn negative_exit_code(all: &crate::run::Tally, strata: &[Sanity]) -> u8 {
    all.exit_code_with(strata.iter().any(|s| !s.holds()))
}

/// One case's comparison.
struct Case {
    id: String,
    report: Result<Report, String>,
    /// For a mutant: its stratum, and whether the oracle rejected it in that stratum's
    /// phases ([`Stratum::phases`]).
    stratum_hit: Option<(Stratum, bool)>,
}

/// A mutant's ledger firings that its member's pristine sources do not have go back to being
/// mismatches: the rules explain Elm bugs left in place, never a change the mutation made.
fn keep_pristine_firings(r: &mut Report, pristine: &std::collections::BTreeSet<String>) {
    let (keep, back): (Vec<String>, Vec<String>) =
        std::mem::take(&mut r.ledger_fired).into_iter().partition(|l| pristine.contains(l));
    r.ledger_fired = keep;
    r.mismatches.extend(back.into_iter().map(|l| match l.split_once(": ") {
        Some((_, line)) => line.to_owned(),
        None => l,
    }));
}

/// Gate A through `through`: the mutants and elm-format's files have no typed build, so no
/// types are compared (Gate B runs on the corpus).
fn compare_verdicts(
    project: &nuni_driver::Project,
    id: &str,
    outcome: Result<crate::oracle::Outcome, crate::oracle::OracleError>,
    through: Phase,
    hooks: &Hooks,
    targets: &std::collections::BTreeSet<String>,
) -> Result<Report, crate::oracle::OracleError> {
    let skipped = Err(crate::oracle::OracleError::Setup("types not compared".into()));
    crate::run::compare_project(project, id, outcome, skipped, through, false, hooks, targets)
}

impl Corpus {
    /// elm-format's cases the suite judges (GLSL ones excluded: nuni does not parse GLSL
    /// blocks), the package root they load against, and how many were excluded.
    pub(crate) fn elm_format_suite(
        &self,
        repo: &str,
        commit: &str,
    ) -> Result<(Vec<PathBuf>, PathBuf, usize), String> {
        let mut cases = Vec::new();
        let mut glsl = 0;
        for dir in self.elm_format_cases(repo, commit)? {
            let modules = module_paths(&dir)?;
            let src = std::fs::read(dir.join(&modules[0])).map_err(|e| e.to_string())?;
            if has_glsl_block(&src) {
                glsl += 1;
            } else {
                cases.push(dir);
            }
        }
        let home = self.oracle.ensure_elm_home().map_err(|e| e.to_string())?;
        Ok((cases, home.join("0.19.1/packages"), glsl))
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
                    let module = nuni_driver::parse_file(src.clone()).name;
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

    /// `negative check`: the whole suite through `CHECKED_THROUGH`, building what is not
    /// cached (at most `jobs` oracle builds at once). Returns the output and the exit code: 1
    /// on any mismatch or nuni internal error, else 2 if anything was not comparable or the
    /// sanity rule fails, else 0.
    pub fn negative_check(
        &self,
        spec: &Spec,
        pinned: bool,
        jobs: usize,
        hooks: &Hooks,
    ) -> Result<(String, u8), String> {
        let through = nuni_suite::runner::CHECKED_THROUGH;
        // The mutants first: a pinned suite whose mutants changed stops before anything is
        // judged.
        let members = self.mutable_members()?;
        let generated = suite_mutants(&members, spec)?;
        if pinned {
            check_mutant_manifest(&self.repo, &generated)?;
        }
        let mut cases: Vec<(&str, Case)> = Vec::new();

        // elm-format's files.
        let mut glsl = 0;
        if let Some((repo, commit)) = &spec.elm_format {
            let (dirs, packages, excluded) = self.elm_format_suite(repo, commit)?;
            glsl = excluded;
            for dir in dirs {
                let id = dir.file_name().expect("a name").to_string_lossy().into_owned();
                let modules = module_paths(&dir)?;
                let pkgs = nuni_elm_project::Packages { root: &packages, solution: None };
                let report = nuni_elm_project::load_with(&dir, &pkgs)
                    .map_err(|e| e.to_string())
                    .and_then(|(p, _)| {
                        let o = self.oracle.run(&dir, Variant::Pristine, &modules);
                        let targets = crate::run::home_targets(&dir, &packages);
                        compare_verdicts(&p, &id, o, through, hooks, &targets)
                            .map_err(|e| e.to_string())
                    });
                cases.push(("elm-format", Case { id, report, stratum_hit: None }));
            }
        }

        // The conformance tests.
        let conformance = self.repo.join("tests/conformance");
        for t in crate::conformance::run_all(&self.oracle, &conformance, through, hooks)? {
            cases.push((
                "conformance",
                Case { id: t.name, report: Ok(t.report), stratum_hit: None },
            ));
        }

        // The mutants. A mutant is a corpus member's sources: the corpus's ledger rules apply
        // (a module the mutation does not reach keeps its Elm bug).
        let ledger = crate::ledger::load(&self.repo)?;
        let m = self.load()?;
        let mut planned = Vec::new();
        for Generated { line: ms, id, drawn } in generated {
            let (member, path, bytes) = drawn?;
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
            // A kernel package's own `Elm.Kernel.X` imports need its `.js` files.
            let kernel = member.dir.join("src/Elm/Kernel");
            for js in std::fs::read_dir(&kernel).into_iter().flatten().flatten() {
                let from = js.path();
                if from.extension().is_some_and(|x| x == "js") {
                    let want = std::fs::read(&from).map_err(|e| e.to_string())?;
                    let to = dir.join("src/Elm/Kernel").join(js.file_name());
                    if std::fs::read(&to).ok().as_ref() != Some(&want) {
                        super::fetch::write_atomic(&to, &want)?;
                    }
                }
            }
            planned.push((id, member, path, dir, ms.op.stratum()));
        }
        // Each mutant is compared as soon as its build is judged, and only its comparison is
        // kept: holding every outcome (each with its member's `.elmi` and `.elmo` bytes) until
        // the end took more than 6 GiB on 2,500 mutants.
        let mut judged_cases: std::collections::BTreeMap<String, Case> =
            std::collections::BTreeMap::new();
        // The ledger firings of each mutated member's pristine sources, computed when a mutant
        // of it fires (rarely): a mutant may keep only those (a mutation must not be excused
        // by a rule that the member, unmutated, does not need).
        let pristine_fired: std::cell::RefCell<
            std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
        > = Default::default();
        let judge = |id: &String,
                     member: &&super::Member,
                     path: &String,
                     dir: &PathBuf,
                     stratum: Stratum,
                     outcome: Result<crate::oracle::Outcome, crate::oracle::OracleError>|
         -> Case {
            let name =
                nuni_elm_project::module_name(Path::new(path.strip_prefix("src/").unwrap_or(path)))
                    .unwrap_or_default();
            // The sanity rule: a mutant counts when the oracle rejects it in its stratum's
            // phases.
            let hit = outcome.as_ref().ok().map(|o: &crate::oracle::Outcome| {
                module_verdicts(o, std::slice::from_ref(&name)).iter().any(|(_, v)| match v {
                    OracleVerdict::Reject(p, _) => stratum.phases().contains(p),
                    _ => false,
                })
            });
            let stratum_hit = hit.map(|h| (stratum, h));
            let src = self.cache.join("src");
            let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&member.solution) };
            let targets = self.dependency_targets(&member.solution);
            let report = nuni_elm_project::load_with(dir, &pkgs)
                .map_err(|e| e.to_string())
                .and_then(|(p, _)| {
                    compare_verdicts(&p, id, outcome, through, hooks, &targets)
                        .map_err(|e| e.to_string())
                })
                .map(|mut r| {
                    crate::ledger::apply_corpus_rules(&ledger, &mut r);
                    if !r.ledger_fired.is_empty() {
                        let mut memo = pristine_fired.borrow_mut();
                        let own = memo.entry(member.key.clone()).or_insert_with(|| {
                            let pristine = member.outcome.clone().ok_or_else(|| {
                                crate::oracle::OracleError::Setup("never built".into())
                            });
                            nuni_elm_project::load_with(&member.dir, &pkgs)
                                .ok()
                                .and_then(|(p, _)| {
                                    compare_verdicts(
                                        &p,
                                        &member.key,
                                        pristine,
                                        through,
                                        hooks,
                                        &targets,
                                    )
                                    .ok()
                                })
                                .map(|mut pr| {
                                    crate::ledger::apply_corpus_rules(&ledger, &mut pr);
                                    pr.ledger_fired.into_iter().collect()
                                })
                                .unwrap_or_default()
                        });
                        keep_pristine_firings(&mut r, own);
                    }
                    r.oracle.clear();
                    r.nuni.clear();
                    r
                });
            Case { id: id.clone(), report, stratum_hit }
        };
        if !planned.is_empty() {
            // Fail once, early, when there is no snapshot to write `registry.dat` from.
            self.registry_dat(&m)?;
            let mut built = 0usize;
            super::parallel(
                &planned,
                jobs,
                |(id, member, _, dir, _)| {
                    let e = &m.packages[&member.key];
                    self.run_staged(&m, id, e, dir, &member.modules, Variant::Pristine)
                },
                |(id, member, path, dir, stratum), r| {
                    built += 1;
                    if built % 100 == 0 {
                        eprintln!("judged {built} of {} mutants", planned.len());
                    }
                    judged_cases.insert(id.clone(), judge(id, member, path, dir, *stratum, r));
                },
            );
        }
        for (id, ..) in &planned {
            let case = judged_cases.remove(id).expect("every mutant was judged");
            cases.push(("mutants", case));
        }

        // The report.
        let judged: Vec<(Stratum, bool)> =
            cases.iter().filter_map(|(_, c)| c.stratum_hit).collect();
        let stratum = |which: Stratum| -> Vec<bool> {
            judged.iter().filter(|(s, _)| *s == which).map(|(_, h)| *h).collect()
        };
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
            for l in &t.ledger_fired {
                out.push_str(&format!("LEDGER {l}\n"));
            }
            lines.push_str(&format!(
                "  {source}: {} cases, {} modules match, {} mismatches, {} internal errors, {} not compared\n",
                t.cases,
                t.matched,
                t.mismatches.len(),
                t.internal.len(),
                t.not_comparable.len()
            ));
            all.merge(t);
        }
        // Each stratum's line: `sanity (names): … at Imports or Names` (the syntax stratum's
        // unlabeled, as the first).
        let strata: Vec<(Sanity, String, String)> = Stratum::ALL
            .into_iter()
            .map(|s| {
                let label =
                    if s == Stratum::Syntax { String::new() } else { format!(" ({})", s.name()) };
                let capital = |p: &Phase| {
                    let n = p.as_str();
                    n[..1].to_uppercase() + &n[1..]
                };
                let phases = s.phases().iter().map(capital).collect::<Vec<_>>().join(" or ");
                (Sanity::of(&stratum(s)), label, format!("at {phases}"))
            })
            .collect();
        out.push_str(&format!(
            "negative check through {}: {} mismatches, {} internal errors, {} not compared, {} unjudged, {} ledger firings\n",
            through.as_str(),
            all.mismatches.len(),
            all.internal.len(),
            all.not_comparable.len(),
            all.unjudged.len(),
            all.ledger_fired.len()
        ));
        out.push_str(&lines);
        out.push_str(&format!("  {}\n", all.first_errors));
        if glsl > 0 {
            out.push_str(&format!("  excluded glsl: {glsl}\n"));
        }
        for (sanity, label, phases) in &strata {
            out.push_str(&format!(
                "  sanity{label}: the oracle rejects {} of {} mutants {phases} ({:.1}%; at least 15% needed)\n",
                sanity.rejected, sanity.judged, sanity.share
            ));
        }
        let sanities: Vec<Sanity> = strata.iter().map(|(s, _, _)| *s).collect();
        Ok((out, negative_exit_code(&all, &sanities)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mutant_manifest_stops_on_every_kind_of_difference() {
        let repo =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/unit-tmp/mutant-manifest");
        std::fs::create_dir_all(repo.join("parity")).unwrap();
        let member = super::super::Member {
            key: "a/b@1.0.0".into(),
            dir: PathBuf::new(),
            modules: Vec::new(),
            outcome: None,
            typed: None,
            crash: None,
            solution: Vec::new(),
        };
        let line = MutantSpec { op: Operator::ALL[0], seed: 1, count: 2 };
        let make = |bytes: &[&[u8]]| -> Vec<Generated<'_>> {
            bytes
                .iter()
                .enumerate()
                .map(|(i, b)| Generated {
                    line: &line,
                    id: format!("x-1-{i}"),
                    drawn: Ok((&member, "src/A.elm".into(), b.to_vec())),
                })
                .collect()
        };
        let pinned = make(&[b"one", b"two"]);
        let check = |g: &[Generated<'_>]| check_mutant_manifest(&repo, g);
        let _ = std::fs::remove_file(repo.join(MUTANT_MANIFEST));
        assert!(check(&pinned).unwrap_err().contains("--record-mutants"));
        std::fs::write(repo.join(MUTANT_MANIFEST), render_mutant_manifest(&pinned).unwrap())
            .unwrap();
        assert_eq!(check(&pinned), Ok(()));
        assert!(
            check(&make(&[b"one", b"2"]))
                .unwrap_err()
                .contains("x-1-1 (a/b@1.0.0 src/A.elm) differs")
        );
        assert!(
            check(&make(&[b"one"]))
                .unwrap_err()
                .contains("x-1-1 is pinned but no longer generated")
        );
        assert!(check(&make(&[b"one", b"two", b"3"])).unwrap_err().contains("x-1-2 is not pinned"));
        let mut failed = make(&[b"one", b"two"]);
        failed[1].drawn = Err("no mutable module found".into());
        assert!(check(&failed).unwrap_err().contains("x-1-1: no mutable module found"));
        let twice = render_mutant_manifest(&pinned).unwrap() + "x-1-0 = 00\n";
        std::fs::write(repo.join(MUTANT_MANIFEST), twice).unwrap();
        assert!(check(&pinned).unwrap_err().contains("x-1-0 is pinned twice"));
        std::fs::write(repo.join(MUTANT_MANIFEST), render_mutant_manifest(&pinned).unwrap())
            .unwrap();
        // The member is part of the digest: the same bytes from another member differ.
        let other = super::super::Member {
            key: "c/d@1.0.0".into(),
            dir: PathBuf::new(),
            modules: Vec::new(),
            outcome: None,
            typed: None,
            crash: None,
            solution: Vec::new(),
        };
        let mut moved = make(&[b"one", b"two"]);
        moved[0].drawn = Ok((&other, "src/A.elm".into(), b"one".to_vec()));
        assert!(check(&moved).unwrap_err().contains("x-1-0 (c/d@1.0.0 src/A.elm) differs"));
    }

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
    fn a_mutant_keeps_only_its_members_pristine_firings() {
        let mut r = Report {
            ledger_fired: vec![
                "ill-typed-recursive-group: Mark.Edit: oracle accept, nuni reject (types)".into(),
                // The mutation's own: nuni accepting what Elm rightly rejects.
                "ill-typed-recursive-group: Mark.Parser: oracle reject (types), nuni accept".into(),
            ],
            ..Report::default()
        };
        let pristine: std::collections::BTreeSet<String> =
            ["ill-typed-recursive-group: Mark.Edit: oracle accept, nuni reject (types)".to_owned()]
                .into();
        keep_pristine_firings(&mut r, &pristine);
        assert_eq!(r.ledger_fired.len(), 1);
        assert_eq!(r.mismatches, ["Mark.Parser: oracle reject (types), nuni accept"]);
    }

    #[test]
    fn the_exit_code_covers_mismatches_not_comparable_cases_and_the_sanity_rule() {
        use crate::run::{Report, Tally};
        let rejecting =
            |n: usize, of: usize| Sanity::of(&(0..of).map(|i| i < n).collect::<Vec<_>>());
        let none = rejecting(0, 0);
        let ok = Tally::default();
        assert_eq!(negative_exit_code(&ok, &[rejecting(150, 1000), none]), 0);
        assert_eq!(negative_exit_code(&ok, &[rejecting(149, 1000), none]), 2, "14.9% is too tame");
        assert_eq!(negative_exit_code(&ok, &[rejecting(0, 0), none]), 0, "no mutants");
        // The names stratum has its own 15%.
        assert_eq!(negative_exit_code(&ok, &[none, rejecting(149, 1000)]), 2, "names too tame");
        assert_eq!(negative_exit_code(&ok, &[none, rejecting(150, 1000)]), 0);
        // So has the types stratum.
        assert_eq!(negative_exit_code(&ok, &[none, none, rejecting(149, 1000)]), 2, "types");
        assert_eq!(negative_exit_code(&ok, &[none, none, rejecting(150, 1000)]), 0);
        let mut nc = Tally::default();
        nc.absorb("x", Err("cannot load".into()));
        assert_eq!(nc.not_comparable, ["x: cannot load"]);
        assert_eq!(negative_exit_code(&nc, &[rejecting(500, 1000), none]), 2);
        let mut bad = Tally::default();
        bad.absorb(
            "y",
            Ok(Report {
                mismatches: vec!["M: oracle accept, nuni reject".into()],
                ..Report::default()
            }),
        );
        assert_eq!(bad.listing(), "MISMATCH y M: oracle accept, nuni reject\n");
        assert_eq!(negative_exit_code(&bad, &[rejecting(149, 1000), none]), 1, "a mismatch wins");
    }

    #[test]
    fn elm_format_cases_are_named_like_elm_paths() {
        // The driver's header reader, as the elm-format cases use it ("Main" without one).
        let name = |s: &[u8]| nuni_driver::parse_file(s.to_vec()).name;
        assert_eq!(name(b"module A.B exposing (..)"), "A.B");
        assert_eq!(name(b"port module P exposing (..)"), "P");
        assert_eq!(name(b"x = 1"), "Main");
        assert_eq!(name(b"module a exposing (..)"), "Main");
        assert_eq!(name(b"module {- A -} B.C exposing (..)"), "B.C");
        assert_eq!(name(b"-- x\nmodule\n  -- y\n  D exposing (..)"), "D");
    }
}
