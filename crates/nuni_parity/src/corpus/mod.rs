//! The corpus: the latest version of every package elm 0.19.1 builds, plus git-pinned projects
//! (plan M2, "Corpus").
//!
//! - `snapshot` fetches `/all-packages` into `parity/all-packages.json`.
//! - `solve` picks the candidates and solves each one's dependencies as Elm would.
//! - `fetch` downloads and verifies every needed version, and excludes GLSL packages.
//! - `build` runs the oracle on every included member in a private `ELM_HOME`.
//! - `report` prints the yield.
//! - `check` compares nuni with every member's cached build, through Syntax (or Names).
//!
//! Every step records into `parity/corpus.toml` and skips what is already done. The syntax
//! negative suite (`negative`) and the measurements (`bench`) build on the same members.

pub mod bench;
pub mod fetch;
pub mod manifest;
pub mod negative;
pub mod registry;
pub mod solver;
pub mod stage;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use fetch::Meta;
use manifest::{Entry, Manifest};
use registry::{Registry, Version, parse_pkg};
use solver::{Constraint, Outline, Outlines, Unsolved};
use stage::{Home, Staged, source_dir};

use crate::elmbin::PkgName;
use crate::oracle::{Oracle, OracleError, RunSpec, Variant};

/// The git-pinned projects (the brief's apps), as `(owner/repo, commit)`. noredink-ui and
/// elm-pages are registry packages, so they are corpus members already.
pub const PROJECTS: &[(&str, &str)] = &[
    ("rtfeldman/elm-spa-example", "cb32acd73c3d346d0064e7923049867d8ce67193"),
    ("elm-in-elm/compiler", "d74bcadeba8b4b9ce4afe70945e63dca3934c8c5"),
    // The most-starred repository named elm-conduit (41 stars, maintained in 2026).
    ("dwayne/elm-conduit", "57f82561c6a97138ace79a58359b800ba8bb3c47"),
];

/// Members built alone, after the parallel pass: the large gate projects.
pub const BUILD_ALONE: &[&str] = &["noredink/noredink-ui", "dillonkearns/elm-pages"];

/// The corpus's files and the oracle.
pub struct Corpus {
    /// The repository root (`parity/` lives there).
    pub repo: PathBuf,
    /// `$NUNI_CACHE/corpus`.
    pub cache: PathBuf,
    /// The oracle.
    pub oracle: Oracle,
}

/// An included corpus member, ready for comparison.
pub struct Member {
    /// `name@version`, or `owner/repo` for a project.
    pub key: String,
    /// Its sources.
    pub dir: PathBuf,
    /// Its module paths, relative to `dir`.
    pub modules: Vec<String>,
    /// The cached oracle outcome.
    pub outcome: Option<crate::oracle::Outcome>,
    /// The cached outcome of the typed build (the `exposing (..)` rewrite), when asked for.
    pub typed: Option<crate::oracle::Outcome>,
    /// Why the oracle crashed building the verdicts variant, when it did (`<variant>-crash`).
    pub crash: Option<String>,
    /// Its dependency solution, `(name, version)`, as the manifest records it.
    pub solution: Vec<(String, String)>,
}

impl Member {
    /// The modules whose syntax the oracle accepted: those it did not report (accepted or
    /// blocked; Elm reports every bad-syntax module).
    pub fn syntax_clean(&self) -> Vec<&String> {
        let Some(o) = &self.outcome else { return Vec::new() };
        if o.report.get("type").and_then(|t| t.as_str()) == Some("error") {
            return Vec::new();
        }
        let reported: BTreeSet<&str> = o.report["errors"]
            .as_array()
            .map(|a| a.iter().filter_map(|e| e["path"].as_str()).collect())
            .unwrap_or_default();
        self.modules
            .iter()
            .filter(|m| !reported.iter().any(|r| r.ends_with(&format!("/{m}"))))
            .collect()
    }
}

/// The oracle cache-key material of a member's build: the snapshot and its solution.
pub fn key_extra(snapshot: &str, e: &Entry) -> String {
    format!("snapshot {snapshot}\n{}", e.deps.join("\n"))
}

/// `name@version`.
pub fn key(pkg: &PkgName, v: Version) -> String {
    format!("{}/{}@{v}", pkg.author, pkg.project)
}

/// Parses `name@version`.
pub fn parse_key(s: &str) -> Option<(PkgName, Version)> {
    let (n, v) = s.split_once('@')?;
    Some((parse_pkg(n)?, Version::parse(v)?))
}

fn today_utc() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

struct MetaOutlines<'a>(&'a Meta);

impl Outlines for MetaOutlines<'_> {
    fn outline(&mut self, pkg: &PkgName, v: Version) -> Result<Option<Outline>, String> {
        let json = self.0.elm_json(pkg, v)?;
        solver::outline_of(&json).map(Some).map_err(|e| format!("{}: {e}", key(pkg, v)))
    }
}

/// Runs `f` over `items` on `jobs` threads, handing each result to `done` on this thread.
fn parallel<T: Sync, R: Send>(
    items: &[T],
    jobs: usize,
    f: impl Fn(&T) -> R + Sync,
    mut done: impl FnMut(&T, R),
) {
    let next = Mutex::new(0usize);
    // Bounded: a worker waits while `done` is behind, so at most about two results per
    // worker exist at once (each oracle outcome holds a member's `.elmi`/`.elmo` bytes).
    let (tx, rx) = std::sync::mpsc::sync_channel(jobs.max(1));
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            let tx = tx.clone();
            let (next, f) = (&next, &f);
            s.spawn(move || {
                loop {
                    let i = {
                        let mut n = next.lock().expect("queue");
                        let i = *n;
                        *n += 1;
                        i
                    };
                    if i >= items.len() || tx.send((i, f(&items[i]))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for (i, r) in rx {
            done(&items[i], r);
        }
    });
}

fn excluded(reason: String, deps: Vec<String>) -> Entry {
    Entry {
        deps,
        status: "excluded".into(),
        reason: Some(reason),
        runner: Some(crate::oracle::RUNNER_VERSION.into()),
        ..Entry::default()
    }
}

/// The roots a package `elm.json` solves over: `dependencies` plus `test-dependencies`
/// (`Elm/Details.hs` `verifyPkg`, `union noDups`).
fn package_roots(elm_json: &serde_json::Value) -> Result<BTreeMap<PkgName, Constraint>, String> {
    let deps = solver::parse_constraints(&elm_json["dependencies"])?;
    let tests = solver::parse_constraints(&elm_json["test-dependencies"])?;
    let mut roots = deps;
    for (p, c) in tests {
        if roots.insert(p.clone(), c).is_some() {
            return Err(format!(
                "{}/{} is both a dependency and a test-dependency",
                p.author, p.project
            ));
        }
    }
    Ok(roots)
}

/// The exact versions an application `elm.json` states (all four maps).
fn application_deps(elm_json: &serde_json::Value) -> Result<Vec<String>, String> {
    let mut out = BTreeSet::new();
    for (section, part) in [
        ("dependencies", "direct"),
        ("dependencies", "indirect"),
        ("test-dependencies", "direct"),
        ("test-dependencies", "indirect"),
    ] {
        if let Some(obj) = elm_json[section][part].as_object() {
            for (k, v) in obj {
                let s = format!("{k}@{}", v.as_str().unwrap_or(""));
                parse_key(&s).ok_or_else(|| format!("bad dependency {s}"))?;
                out.insert(s);
            }
        }
    }
    Ok(out.into_iter().collect())
}

/// Whether an exclusion was recorded by `build` (and so is re-judged when the runner changes).
fn is_build_exclusion(e: &Entry) -> bool {
    !e.included()
        && e.reason.as_deref().is_some_and(|r| {
            ["unbuildable: ", "oracle-crash", "oracle-timeout", "project-error"]
                .iter()
                .any(|p| r.starts_with(p))
                && !r.starts_with("unbuildable: solver: no solution")
                && !r.starts_with("unbuildable: solver: step limit")
                && !r.contains("both a dependency and a test-dependency")
        })
}

fn current_runner(e: &Entry) -> bool {
    e.runner.as_deref() == Some(crate::oracle::RUNNER_VERSION)
}

/// What the stripped corpus's annotation check found ([`annotation_instances`]).
#[derive(Default, Debug, PartialEq)]
struct Instances {
    /// Types compared.
    checked: usize,
    /// Candidates with no pristine type or an unparsable one (counted, never silent).
    skipped: usize,
    /// Less general outside a recursive group: mismatches.
    failed: Vec<String>,
    /// Less general in a recursive group: unjudged.
    grouped: Vec<String>,
}

/// The stripped corpus's independent check where Elm's types are no oracle: the types the
/// `ill-typed-recursive-group` rule exempts, and every type of a member elm crashed on. nuni's
/// stripped type must be at least as general as nuni's type of the pristine definition, which
/// Gate B checks against Elm's on the corpus (for an annotated definition, the annotation Elm
/// accepted). A member of a recursive group may legitimately be less general once stripped:
/// the annotations let the group's members use each other at several types, and without them
/// the group is monomorphic (rluiten/trie's `updateAddTrieDict` keeps `comparable` annotated
/// and becomes `String`); those are unjudged lines. `crashed`: compare every type of the
/// report's nuni records, not only the exempted ones.
fn annotation_instances(
    dir: &Path,
    pkgs: &nuni_elm_project::Packages<'_>,
    r: &crate::run::Report,
    crashed: bool,
) -> Instances {
    let candidates: Vec<(String, String, String)> = if crashed {
        // Accepted modules only: a rejected module's types are checked by nothing.
        r.nuni
            .iter()
            .filter(|rec| rec.verdict == crate::record::Verdict::Accept)
            .flat_map(|rec| {
                rec.types.iter().map(|(d, t)| (rec.module.clone(), d.clone(), t.clone()))
            })
            .collect()
    } else {
        // `ill-typed-recursive-group: M.d: oracle Some("…"), nuni Some("T")`.
        r.ledger_fired
            .iter()
            .filter(|l| {
                l.starts_with("ill-typed-recursive-group: ") && l.contains(": oracle Some(")
            })
            .map(|l| {
                let parsed = (|| {
                    let line = l.strip_prefix("ill-typed-recursive-group: ")?;
                    let (def, rest) = line.split_once(": oracle Some(")?;
                    let ty = rest.split_once("nuni Some(\"")?.1.strip_suffix("\")")?;
                    let (module, name) = def.rsplit_once('.')?;
                    Some((module.to_owned(), name.to_owned(), ty.to_owned()))
                })();
                // An unreadable line is a candidate with no type: counted as skipped.
                parsed.unwrap_or_else(|| (String::new(), String::new(), String::new()))
            })
            .collect()
    };
    if candidates.is_empty() {
        return Instances::default();
    }
    let Ok((project, _)) = nuni_elm_project::load_with(dir, pkgs) else {
        return Instances { skipped: candidates.len(), ..Instances::default() };
    };
    let options = nuni_driver::Options {
        retain: nuni_driver::Retain::TypedIr,
        through: nuni_base::Phase::Types,
        ..Default::default()
    };
    let result = nuni_driver::check(&project, &options);
    let mut pristine: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    // Only the pristine modules nuni accepts: Gate B checks those types against Elm's.
    for m in result
        .modules
        .iter()
        .filter(|m| m.package == project.root && m.verdict == nuni_driver::Verdict::Accept)
    {
        pristine.insert(m.name.clone(), crate::nuni_side::module_types(m, &result.interner));
    }
    judge_instances(&candidates, &pristine, &r.facts.unannotated_recursive, &r.facts.refs)
}

/// [`annotation_instances`]' judgement, given the candidates `(module, definition, stripped
/// type)`, the pristine types by module and definition, the recursive groups' members and
/// each definition's references. A failure is unjudged when the definition is a group member,
/// or refers (transitively) to a group member that failed: its type follows that member's
/// legitimate specialization (Janiczek/elm-syntax-type-inference: `functionMember`, in a
/// group, is used at `LetDeclaration`, and `topLevelMember`, calling it, follows).
fn judge_instances(
    candidates: &[(String, String, String)],
    pristine: &BTreeMap<String, BTreeMap<String, String>>,
    groups: &BTreeMap<String, BTreeSet<String>>,
    refs: &crate::run::Refs,
) -> Instances {
    let mut out = Instances::default();
    let mut outside = Vec::new();
    let mut specialized: BTreeSet<(String, String)> = BTreeSet::new();
    for (module, name, stripped) in candidates {
        let parsed = pristine.get(module).and_then(|t| t.get(name)).and_then(|p| {
            Some((p, crate::normtype::parse(stripped).ok()?, crate::normtype::parse(p).ok()?))
        });
        let Some((p, g, s)) = parsed else {
            out.skipped += 1;
            continue;
        };
        out.checked += 1;
        if let Some(at) = crate::instance::mismatch(&g, &s) {
            let line = format!(
                "{module}.{name}: nuni's stripped type is not as general as the pristine one, at {at}: stripped {stripped}, pristine {p}"
            );
            if groups.get(module).is_some_and(|ds| ds.contains(name)) {
                specialized.insert((module.clone(), name.clone()));
                out.grouped.push(format!("{line} (a recursive group's member)"));
            } else {
                outside.push((module.clone(), name.clone(), line));
            }
        }
    }
    // What refers to a specialized member, to a fixpoint.
    loop {
        let before = specialized.len();
        for (m, defs) in refs {
            for (d, targets) in defs {
                if targets.iter().any(|t| specialized.contains(t)) {
                    specialized.insert((m.clone(), d.clone()));
                }
            }
        }
        if specialized.len() == before {
            break;
        }
    }
    for (m, d, line) in outside {
        if specialized.contains(&(m, d)) {
            out.grouped.push(format!("{line} (uses a specialized recursive group's member)"));
        } else {
            out.failed.push(line);
        }
    }
    out
}

/// The modules (paths relative to `dir`) the pristine build gave an interface and the typed
/// build `typed` did not.
fn missing_interfaces(
    dir: &Path,
    modules: &[String],
    pristine: &crate::oracle::Outcome,
    typed: &crate::oracle::Outcome,
) -> Vec<String> {
    modules
        .iter()
        .filter(|path| {
            // A file whose header names another module (a stale copy) is not that module.
            let name = module_name(dir, path);
            let elmi = crate::oracle::elmi_name(&name);
            path.ends_with(&format!("{}.elm", name.replace('.', "/")))
                && pristine.elmi.contains_key(&elmi)
                && !typed.elmi.contains_key(&elmi)
        })
        .cloned()
        .collect()
}

/// The module name a file declares (its header).
fn module_name(dir: &Path, path: &str) -> String {
    std::fs::read(dir.join(path)).map(|b| nuni_driver::parse_file(b).name).unwrap_or_default()
}

/// The module files under a project's source directories (paths relative to the project),
/// sorted.
pub fn module_paths(dir: &Path) -> Result<Vec<String>, String> {
    let text =
        std::fs::read(dir.join("elm.json")).map_err(|e| format!("{}: {e}", dir.display()))?;
    let json: serde_json::Value = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    let dirs = crate::oracle::source_dirs_of(&json)?.unwrap_or_default();
    fn walk(root: &Path, d: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
        for e in std::fs::read_dir(d)? {
            let p = e?.path();
            // As in `oracle::read_project`: symlinks are never followed.
            let ty = std::fs::symlink_metadata(&p)?.file_type();
            if ty.is_symlink() {
                continue;
            }
            if ty.is_dir() {
                walk(root, &p, out)?;
            } else if p.extension().is_some_and(|x| x == "elm") {
                out.push(p.strip_prefix(root).expect("under root").to_string_lossy().into_owned());
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    for d in dirs {
        let from = dir.join(&d);
        if from.is_dir() {
            let mut found = Vec::new();
            walk(&from, &from, &mut found).map_err(|e| format!("{}: {e}", from.display()))?;
            // Only paths that name a module (`A/B.elm`); Elm rejects others as UNEXPECTED FILE
            // NAME, and Elm users never build them (templates, scripts).
            let base = Path::new(&d);
            out.extend(
                found
                    .into_iter()
                    .filter(|f| nuni_elm_project::is_module_path(Path::new(f)))
                    .map(|f| base.join(f).to_string_lossy().into_owned()),
            );
        }
    }
    out.sort();
    Ok(out)
}

impl Corpus {
    fn manifest_path(&self) -> PathBuf {
        self.repo.join("parity/corpus.toml")
    }

    fn snapshot_path(&self) -> PathBuf {
        self.repo.join("parity/all-packages.json")
    }

    fn meta(&self) -> Meta {
        Meta { root: self.cache.join("meta") }
    }

    /// The manifest, or an empty one.
    pub fn load(&self) -> Result<Manifest, String> {
        match std::fs::read_to_string(self.manifest_path()) {
            Ok(t) => Manifest::parse(&t),
            Err(_) => Ok(Manifest::default()),
        }
    }

    fn save(&self, m: &Manifest) -> Result<(), String> {
        fetch::write_atomic(&self.manifest_path(), m.render().as_bytes())
    }

    fn registry(&self) -> Result<Registry, String> {
        let bytes = std::fs::read(self.snapshot_path()).map_err(|e| {
            format!("{}: {e} (run `corpus snapshot`)", self.snapshot_path().display())
        })?;
        Registry::from_all_packages(&bytes)
    }

    /// `snapshot`: fetches `/all-packages`.
    pub fn snapshot(&self) -> Result<String, String> {
        let bytes = fetch::get("https://package.elm-lang.org/all-packages")?;
        let reg = Registry::from_all_packages(&bytes)?;
        fetch::write_atomic(&self.snapshot_path(), &bytes)?;
        let mut m = self.load()?;
        m.snapshot_date = today_utc();
        m.snapshot_sha256 = crate::oracle::sha256_hex(&bytes);
        self.save(&m)?;
        Ok(format!(
            "snapshot {}: {} packages, {} versions",
            m.snapshot_date,
            reg.versions.len(),
            reg.count()
        ))
    }

    /// `solve`: candidates and their solutions.
    pub fn solve(&self, jobs: usize) -> Result<String, String> {
        let reg = self.registry()?;
        let meta = self.meta();
        let mut m = self.load()?;
        let newest: Vec<(PkgName, Version)> =
            reg.versions.iter().map(|(p, vs)| (p.clone(), vs[0])).collect();
        let (mut candidates, mut skipped) = (0usize, 0usize);
        parallel(
            &newest,
            jobs,
            |(pkg, v)| -> Result<Option<Entry>, String> {
                let json = meta.elm_json(pkg, *v)?;
                let outline = solver::outline_of(&json)?;
                if !outline.elm.satisfies(solver::COMPILER) {
                    return Ok(None);
                }
                let roots = match package_roots(&json) {
                    Ok(r) => r,
                    Err(e) => return Ok(Some(excluded(format!("unbuildable: {e}"), vec![]))),
                };
                Ok(Some(match solver::solve(&reg, &mut MetaOutlines(&meta), &roots) {
                    Ok(sol) => Entry {
                        deps: sol.iter().map(|(p, v)| key(p, *v)).collect(),
                        status: "included".into(),
                        ..Entry::default()
                    },
                    Err(Unsolved::NoSolution) => {
                        excluded("unbuildable: solver: no solution".into(), vec![])
                    }
                    Err(Unsolved::TooManySteps) => {
                        excluded("unbuildable: solver: step limit".into(), vec![])
                    }
                    Err(Unsolved::Error(e)) => excluded(format!("unfetchable: {e}"), vec![]),
                }))
            },
            |(pkg, v), r| match r {
                Ok(Some(e)) => {
                    candidates += 1;
                    let k = key(pkg, *v);
                    // Keep a recorded build result when the solution is unchanged; fetch
                    // failures and the GLSL scan are redone.
                    let keep = m.packages.get(&k).is_some_and(|old| {
                        old.deps == e.deps
                            && !e.deps.is_empty()
                            && !old.reason.as_deref().is_some_and(|r| {
                                r.starts_with("unfetchable") || r.starts_with("glsl")
                            })
                    });
                    if !keep {
                        m.packages.insert(k, e);
                    }
                }
                Ok(None) => skipped += 1,
                Err(e) => {
                    candidates += 1;
                    m.packages.insert(key(pkg, *v), excluded(format!("unfetchable: {e}"), vec![]));
                }
            },
        );
        // Drop entries for versions that are no longer the newest.
        let current: BTreeSet<String> = newest.iter().map(|(p, v)| key(p, *v)).collect();
        m.packages.retain(|k, _| current.contains(k));
        self.solve_projects(&reg, &meta, &mut m)?;
        self.save(&m)?;
        Ok(format!("{candidates} candidates ({skipped} packages do not admit 0.19.1)"))
    }

    fn project_dir(&self, repo: &str, commit: &str) -> PathBuf {
        self.cache.join("projects").join(repo).join(commit)
    }

    fn solve_projects(&self, reg: &Registry, meta: &Meta, m: &mut Manifest) -> Result<(), String> {
        for (repo, pinned) in PROJECTS {
            let commit = (*pinned).to_owned();
            let dir = self.project_dir(repo, &commit);
            if !dir.join("elm.json").exists() {
                git_fetch(repo, &commit, &dir)?;
            }
            let json: serde_json::Value = serde_json::from_slice(
                &std::fs::read(dir.join("elm.json")).map_err(|e| format!("{repo}: {e}"))?,
            )
            .map_err(|e| format!("{repo} elm.json: {e}"))?;
            let mut e = if json["type"] == "application" {
                match application_deps(&json) {
                    Ok(deps) => Entry { deps, status: "included".into(), ..Entry::default() },
                    Err(err) => excluded(format!("unbuildable: {err}"), vec![]),
                }
            } else {
                match package_roots(&json).and_then(|r| {
                    solver::solve(reg, &mut MetaOutlines(meta), &r)
                        .map_err(|u| format!("solver: {u:?}"))
                }) {
                    Ok(sol) => Entry {
                        deps: sol.iter().map(|(p, v)| key(p, *v)).collect(),
                        status: "included".into(),
                        ..Entry::default()
                    },
                    Err(err) => excluded(format!("unbuildable: {err}"), vec![]),
                }
            };
            e.fields.insert("commit".into(), commit);
            let dirs: Vec<String> = if json["type"] == "application" {
                json["source-directories"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|d| d.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default()
            } else {
                vec!["src".into()]
            };
            e.fields.insert("source-directories".into(), dirs.join(","));
            let keep = m
                .projects
                .get(*repo)
                .is_some_and(|old| old.deps == e.deps && old.fields == e.fields);
            if !keep {
                m.projects.insert((*repo).to_owned(), e);
            }
        }
        Ok(())
    }

    /// `fetch`: every needed version, verified; then the GLSL exclusion.
    pub fn fetch(&self, jobs: usize) -> Result<String, String> {
        let meta = self.meta();
        let mut m = self.load()?;
        let mut needed: BTreeSet<String> = BTreeSet::new();
        for (k, e) in m.packages.iter().chain(m.projects.iter()) {
            if e.included() {
                if m.packages.contains_key(k) {
                    needed.insert(k.clone());
                }
                needed.extend(e.deps.iter().cloned());
            }
        }
        let todo: Vec<String> = needed
            .into_iter()
            .filter(|k| {
                let (p, v) = parse_key(k).expect("manifest keys parse");
                !m.sources.contains_key(k)
                    || !source_dir(&self.cache, &p, v).join("elm.json").exists()
            })
            .collect();
        let mut failed: BTreeMap<String, String> = BTreeMap::new();
        let total = todo.len();
        parallel(
            &todo,
            jobs,
            |k| -> Result<String, String> {
                let (p, v) = parse_key(k).expect("manifest keys parse");
                let (url, hash) = meta.endpoint(&p, v)?;
                let dest = source_dir(&self.cache, &p, v);
                if !dest.join("elm.json").exists() {
                    let zip = fetch::get(&url)?;
                    let got = fetch::sha1_hex(&zip);
                    if got != hash {
                        return Err(format!("{k}: SHA-1 {got}, endpoint says {hash}"));
                    }
                    fetch::extract_zip(&zip, &dest)?;
                }
                // Elm's solver writes the website's `elm.json` into the package directory
                // before extracting the zipball over it (`Deps/Solver.hs` `getConstraints`), so a
                // zipball without one still installs: use the website's.
                if !dest.join("elm.json").exists() {
                    fetch::write_atomic(&dest.join("elm.json"), &meta.elm_json_bytes(&p, v)?)?;
                }
                Ok(hash)
            },
            |k, r| match r {
                Ok(hash) => {
                    m.sources.insert(k.clone(), hash);
                }
                Err(e) => {
                    failed.insert(k.clone(), e);
                }
            },
        );
        // A member whose own source or a dependency failed is unfetchable. GLSL is outside
        // nuni's language (it rejects every `[glsl| … |]` block), so a member using it, or
        // depending on a package that does, is excluded: nuni checks dependencies too.
        let mut glsl = 0;
        let mut glsl_of: BTreeMap<String, bool> = BTreeMap::new();
        let mut uses = |k: &str| -> bool {
            *glsl_of.entry(k.to_owned()).or_insert_with(|| {
                let (p, v) = parse_key(k).expect("manifest keys parse");
                uses_glsl(&source_dir(&self.cache, &p, v))
            })
        };
        let names: Vec<String> = m.packages.keys().cloned().collect();
        for k in names {
            let e = m.packages.get_mut(&k).expect("present");
            if !e.included() {
                continue;
            }
            if let Some(f) = std::iter::once(&k).chain(e.deps.iter()).find_map(|d| failed.get(d)) {
                *e = excluded(format!("unfetchable: {f}"), e.deps.clone());
                continue;
            }
            if uses(&k) {
                *e = excluded("glsl".into(), e.deps.clone());
                glsl += 1;
            } else if let Some(d) = e.deps.iter().find(|d| uses(d)) {
                *e = excluded(format!("glsl: a dependency uses it ({d})"), e.deps.clone());
                glsl += 1;
            }
        }
        for e in m.projects.values_mut() {
            if !e.included() {
                continue;
            }
            if let Some(f) = e.deps.iter().find_map(|d| failed.get(d)) {
                *e = excluded(format!("unfetchable: {f}"), e.deps.clone());
            } else if let Some(d) = e.deps.iter().find(|d| uses(d)) {
                *e = excluded(format!("glsl: a dependency uses it ({d})"), e.deps.clone());
                glsl += 1;
            }
        }
        self.save(&m)?;
        Ok(format!(
            "fetched {} of {total} versions; {} failed; {glsl} members excluded for GLSL",
            total - failed.len(),
            failed.len()
        ))
    }

    fn registry_dat(&self, m: &Manifest) -> Result<PathBuf, String> {
        let path = self.cache.join(format!(
            "registry-{}.dat",
            &m.snapshot_sha256[..12.min(m.snapshot_sha256.len())]
        ));
        if !path.exists() {
            fetch::write_atomic(&path, &self.registry()?.encode())?;
        }
        Ok(path)
    }

    /// The staged versions of a solution, with their fingerprints.
    fn staged(&self, meta: &Meta, deps: &[String]) -> Result<Vec<Staged>, String> {
        let solution: BTreeMap<PkgName, Version> =
            deps.iter().map(|d| parse_key(d).expect("manifest keys parse")).collect();
        solution
            .iter()
            .map(|(p, v)| {
                let outline = solver::outline_of(&meta.elm_json(p, *v)?)?;
                let fingerprint = outline
                    .deps
                    .keys()
                    .filter_map(|d| solution.get(d).map(|dv| (d.clone(), *dv)))
                    .collect();
                Ok(Staged { pkg: p.clone(), version: *v, fingerprint })
            })
            .collect()
    }

    /// Where a member's sources are.
    fn member_dir(&self, k: &str, e: &Entry) -> PathBuf {
        match e.fields.get("commit") {
            Some(commit) => self.project_dir(k, commit),
            None => {
                let (p, v) = parse_key(k).expect("package keys parse");
                source_dir(&self.cache, &p, v)
            }
        }
    }

    /// The oracle's pristine build of `modules` of `dir` (a member's sources, or a copy of them)
    /// in a private home named `name`, holding exactly `e`'s solution. A cached build is read
    /// without staging a home.
    #[allow(clippy::too_many_arguments)]
    fn run_staged(
        &self,
        m: &Manifest,
        name: &str,
        e: &Entry,
        dir: &Path,
        modules: &[String],
        variant: Variant,
    ) -> Result<crate::oracle::Outcome, OracleError> {
        self.run_staged_only(m, name, e, dir, modules, variant, None)
    }

    /// [`Corpus::run_staged`] rewriting only the file `only` (D12's per-module fallback).
    #[allow(clippy::too_many_arguments)]
    fn run_staged_only(
        &self,
        m: &Manifest,
        name: &str,
        e: &Entry,
        dir: &Path,
        modules: &[String],
        variant: Variant,
        only: Option<&str>,
    ) -> Result<crate::oracle::Outcome, OracleError> {
        let key_extra = key_extra(&m.snapshot_sha256, e);
        if let Some(o) = self.oracle.cached_only(dir, variant, modules, &key_extra, only)? {
            return Ok(o);
        }
        let staged = self.staged(&self.meta(), &e.deps).map_err(OracleError::Setup)?;
        let home = Home::create(
            &self.cache.join("homes"),
            &self.cache,
            &self.cache.join("artifacts"),
            &self.registry_dat(m).map_err(OracleError::Setup)?,
            name,
            staged,
        )
        .map_err(OracleError::Setup)?;
        let secs = (120 + 2 * modules.len() as u64).min(1200);
        let spec = RunSpec {
            elm_home: Some(&home.dir),
            key_extra: &key_extra,
            timeout: Duration::from_secs(secs),
            rewrite_only: only,
        };
        let o = self.oracle.run_with(dir, variant, modules, &spec)?;
        if !o.cached {
            home.write_back(&self.cache.join("artifacts")).map_err(OracleError::Setup)?;
        }
        Ok(o)
    }

    /// Builds one member with the oracle in a private home. `Ok(None)`: included.
    fn build_one(
        &self,
        m: &Manifest,
        k: &str,
        e: &Entry,
    ) -> Result<Result<Option<String>, String>, String> {
        let dir = self.member_dir(k, e);
        let modules = match module_paths(&dir) {
            Ok(m) => m,
            Err(why) if why.contains("escapes the project") => {
                return Ok(Ok(Some(format!("unbuildable: {why}"))));
            }
            Err(why) => return Err(why),
        };
        if modules.is_empty() {
            return Ok(Ok(Some("unbuildable: no modules".into())));
        }
        let name = k.replace(['/', '@'], "_");
        match self.run_staged(m, &name, e, &dir, &modules, Variant::Pristine) {
            Ok(o) => {
                let title = o.report.get("title").and_then(|t| t.as_str());
                Ok(Ok(match (o.report.get("type").and_then(|t| t.as_str()), title) {
                    // Elm's offline `NoOfflineSolution` (no solution among the staged versions).
                    (Some("error"), Some(t @ "TROUBLE VERIFYING DEPENDENCIES")) => {
                        Some(format!("unbuildable: solver: {t}"))
                    }
                    (Some("error"), Some(t)) if t != "IMPORT CYCLE" => {
                        Some(format!("unbuildable: {t}"))
                    }
                    _ => None,
                }))
            }
            Err(OracleError::Failure(why)) => Ok(Err(why)),
            Err(e @ (OracleError::Setup(_) | OracleError::Unavailable(_))) => Err(e.to_string()),
        }
    }

    /// `build --variant V` for a variant other than pristine: builds it for every included
    /// member (one at a time, as fresh builds are large) and lists the members where it fails
    /// though the pristine build did not (a rewrite that breaks the project: D12's fallback is
    /// for those). Inclusion is the pristine build's alone, so the manifest is not changed.
    pub fn build_variant(&self, variant: Variant, jobs: usize) -> Result<String, String> {
        let m = self.load()?;
        let members: Vec<(String, Entry)> = m
            .packages
            .iter()
            .chain(m.projects.iter())
            .filter(|(_, e)| e.included())
            .map(|(k, e)| (k.clone(), e.clone()))
            .collect();
        let title = |o: &crate::oracle::Outcome| {
            (o.report.get("type").and_then(|t| t.as_str()) == Some("error"))
                .then(|| o.report.get("title").and_then(|t| t.as_str()).unwrap_or("").to_owned())
        };
        let mut broken = Vec::new();
        // The members whose build of this variant crashed the oracle, by why (recorded in the
        // manifest as `<input key> <why>`, as a crashed build is not cached: the check tells
        // them from unbuilt ones, and from ones whose bytes changed since).
        let mut crashed: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut n_fallback = 0usize;
        // Files a stripped variant leaves as they are (nuni cannot parse them).
        let mut unstripped: Vec<String> = Vec::new();
        let mut setup = None;
        let mut n = 0usize;
        parallel(
            &members,
            jobs,
            |(k, e)| {
                let dir = self.member_dir(k, e);
                let modules = module_paths(&dir)?;
                let name = k.replace(['/', '@'], "_");
                // The build this variant is compared with: the one the check takes verdicts
                // from (so D12's fallback set is the check's).
                let base = match variant {
                    Variant::StrippedRewrite => Variant::StrippedAnnotations,
                    _ => Variant::Pristine,
                };
                let pristine = self.run_staged(&m, &name, e, &dir, &modules, base);
                let other = self.run_staged(&m, &name, e, &dir, &modules, variant);
                let other = other.map_err(|err| {
                    let key = self
                        .oracle
                        .input_key(&dir, variant, &modules, &key_extra(&m.snapshot_sha256, e))
                        .unwrap_or_default();
                    format!("{key} {}", err.to_string().lines().next().unwrap_or(""))
                });
                // D12's fallback: a module the whole rewrite left without an interface (its
                // importers' names became ambiguous) is built again with only it rewritten.
                let mut fallbacks = 0usize;
                if variant.rewritten()
                    && let (Ok(p), Ok(o)) = (&pristine, &other)
                {
                    for path in missing_interfaces(&dir, &modules, p, o) {
                        self.run_staged_only(&m, &name, e, &dir, &modules, variant, Some(&path))
                            .map_err(|e| e.to_string())?;
                        fallbacks += 1;
                    }
                }
                let kept: Vec<String> = if variant.stripped() {
                    modules
                        .iter()
                        .filter(|p| {
                            std::fs::read_to_string(dir.join(p))
                                .is_ok_and(|t| !crate::oracle::strippable(&t))
                        })
                        .cloned()
                        .collect()
                } else {
                    Vec::new()
                };
                Ok::<_, String>((pristine, other, fallbacks, kept))
            },
            |(k, _), r| {
                let r = r.map(|(p, o, f, kept)| {
                    unstripped.extend(kept.into_iter().map(|path| format!("{k} {path}")));
                    (p, o, f)
                });
                n += 1;
                if n % 100 == 0 {
                    eprintln!("built {n} of {}", members.len());
                }
                match r {
                    Ok((Ok(p), Ok(o), fallbacks)) => {
                        crashed.insert(k.clone(), None);
                        n_fallback += fallbacks;
                        // A project error the pristine build does not have (a module's own
                        // error is a verdict the stripped corpus compares, not a breakage).
                        if title(&p).is_none()
                            && o.report.get("type").and_then(|t| t.as_str()) == Some("error")
                        {
                            broken.push(format!("{k}: {}", title(&o).unwrap_or_default()));
                        }
                    }
                    Ok((Ok(_), Err(e), _)) => {
                        broken.push(format!("{k}: {e}"));
                        crashed.insert(k.clone(), Some(e));
                    }
                    Ok((Err(e), _, _)) => broken.push(format!("{k}: {e}")),
                    Err(s) => setup = Some(s),
                }
            },
        );
        if let Some(s) = setup {
            return Err(s);
        }
        let mut manifest = self.load()?;
        let field = format!("{}-crash", variant.name());
        for (k, why) in crashed {
            let table = if manifest.packages.contains_key(&k) {
                &mut manifest.packages
            } else {
                &mut manifest.projects
            };
            if let Some(e) = table.get_mut(&k) {
                match why {
                    Some(w) => {
                        e.fields.insert(field.clone(), w.lines().next().unwrap_or("").to_owned())
                    }
                    None => e.fields.remove(&field),
                };
            }
        }
        self.save(&manifest)?;
        let mut out = String::new();
        for b in &broken {
            out.push_str(&format!("BROKEN {b}\n"));
        }
        for u in &unstripped {
            out.push_str(&format!("UNSTRIPPED {u}\n"));
        }
        out.push_str(&format!(
            "built {variant:?} for {} members; {} fail where the build they are compared with does not; {n_fallback} modules built alone (D12's per-module rewrite); {} files left unstripped",
            members.len(),
            broken.len(),
            unstripped.len()
        ));
        Ok(out)
    }

    /// `build`: the oracle side of every included member.
    pub fn build(&self, jobs: usize, retry_excluded: bool) -> Result<String, String> {
        let mut m = self.load()?;
        // Fail early when there is no snapshot to write `registry.dat` from.
        self.registry_dat(&m)?;
        let members: Vec<(String, Entry)> = m
            .packages
            .iter()
            .chain(m.projects.iter())
            .filter(|(_, e)| {
                e.included() || (is_build_exclusion(e) && (retry_excluded || !current_runner(e)))
            })
            .map(|(k, e)| (k.clone(), e.clone()))
            .collect();
        let alone = |k: &str| BUILD_ALONE.iter().any(|a| k.starts_with(&format!("{a}@")));
        let (first, later): (Vec<_>, Vec<_>) = members.into_iter().partition(|(k, _)| !alone(k));
        let mut retry = Vec::new();
        let mut outcome: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut setup: Option<String> = None;
        let mut n = 0usize;
        parallel(
            &first,
            jobs,
            |(k, e)| self.build_one(&m, k, e),
            |(k, e), r| {
                n += 1;
                if n % 100 == 0 {
                    eprintln!("built {n} of {}", first.len());
                }
                match r {
                    Ok(Ok(x)) => {
                        outcome.insert(k.clone(), x);
                    }
                    Ok(Err(_)) => retry.push((k.clone(), e.clone())),
                    Err(s) => setup = Some(s),
                }
            },
        );
        if let Some(s) = setup {
            // Keep what was learned before stopping.
            self.record(&mut m, outcome)?;
            return Err(format!("oracle setup failed: {s}"));
        }
        // Failures are retried once, alone. The large gate projects build alone, with the same
        // single retry.
        let once = |k: &str, e: &Entry| self.build_one(&m, k, e);
        let mut final_failures = Vec::new();
        for (k, e) in &later {
            match once(k, e)? {
                Ok(x) => {
                    outcome.insert(k.clone(), x);
                }
                Err(_) => retry.push((k.clone(), e.clone())),
            }
        }
        for (k, e) in &retry {
            match once(k, e)? {
                Ok(x) => {
                    outcome.insert(k.clone(), x);
                }
                Err(why) => final_failures.push((k.clone(), why)),
            }
        }
        for (k, why) in final_failures {
            let reason = if why.starts_with("timeout") {
                format!("oracle-timeout: {why}")
            } else {
                format!("oracle-crash: {}", why.lines().next().unwrap_or(""))
            };
            outcome.insert(k, Some(reason));
        }
        let excluded_now = self.record(&mut m, outcome)?;
        Ok(format!("built {} members; {excluded_now} excluded", first.len() + later.len()))
    }

    /// Records build outcomes (`Some(reason)` excludes) and saves; returns the exclusions.
    fn record(
        &self,
        m: &mut Manifest,
        outcome: BTreeMap<String, Option<String>>,
    ) -> Result<usize, String> {
        let mut excluded_now = 0;
        for (k, x) in outcome {
            let table = if m.packages.contains_key(&k) { &mut m.packages } else { &mut m.projects };
            let e = table.get_mut(&k).expect("a member");
            let fields = std::mem::take(&mut e.fields);
            *e = match x {
                Some(reason) => {
                    excluded_now += 1;
                    excluded(reason, e.deps.clone())
                }
                None => {
                    Entry { deps: e.deps.clone(), status: "included".into(), ..Entry::default() }
                }
            };
            e.fields = fields;
        }
        self.save(m)?;
        Ok(excluded_now)
    }

    /// `check`: nuni against every included member's cached oracle builds, through `through`:
    /// verdicts from the pristine build, and through Types the types (Gate B) from the
    /// `exposing (..)` rewrite. `stripped`: the annotation-stripped corpus, nuni checking the
    /// same stripped bytes (edited in memory) against the two stripped builds. Returns the
    /// output and the exit code: 1 on any mismatch or nuni internal error, else 2 if anything
    /// was not comparable, else 0.
    pub fn check(
        &self,
        through: nuni_base::Phase,
        stripped: bool,
        hooks: &crate::run::Hooks,
    ) -> Result<(String, u8), String> {
        let mut tally = crate::run::Tally::default();
        let src = self.cache.join("src");
        let (verdicts, types) = if stripped {
            (Variant::StrippedAnnotations, Variant::StrippedRewrite)
        } else {
            (Variant::Pristine, Variant::RewriteExposing)
        };
        let gate_b = through >= nuni_base::Phase::Types;
        let ledger = crate::ledger::load(&self.repo)?;
        let mut annotations = Instances::default();
        for m in self.members_with(verdicts, gate_b.then_some(types))? {
            let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&m.solution) };
            // A member the oracle crashed on, the crash a ledgered one: nothing to compare,
            // but nuni still checks it (its internal errors and the hooks' findings count).
            let ledgered_crash = match (&m.outcome, &m.crash) {
                (None, Some(why)) => {
                    crate::ledger::crash_entry(&ledger, why).map(|e| (e.id.clone(), why.clone()))
                }
                _ => None,
            };
            let crashed = m.crash.clone();
            let typed = m.typed;
            let outcome = match (&ledgered_crash, m.outcome) {
                (Some((_, why)), None) => Some(Err(OracleError::Failure(why.clone()))),
                (_, o) => o.map(Ok),
            };
            let loaded = outcome.map(|o| {
                let project = nuni_elm_project::load_with(&m.dir, &pkgs).map(|(mut p, _)| {
                    if stripped {
                        let root = p.root;
                        for module in &mut p.packages[root].modules {
                            if let Ok(text) = std::str::from_utf8(&module.bytes)
                                && let Some(new) = crate::oracle::strip_annotations(text)
                            {
                                module.bytes = new.into_bytes();
                            }
                        }
                    }
                    p
                });
                (o, project)
            });
            let report = match loaded {
                None => Err(match crashed {
                    Some(why) => format!("the oracle crashed (not ledgered): {why}"),
                    None => "never built (run `corpus build`)".to_owned(),
                }),
                Some((_, Err(e))) => Err(format!("nuni cannot load it: {e}")),
                Some((outcome, Ok(project))) => {
                    let typed = typed.ok_or_else(|| {
                        OracleError::Setup(format!(
                            "no {types:?} build (run `corpus build --variant {}`)",
                            if stripped { "stripped-rewrite" } else { "rewrite-exposing" }
                        ))
                    });
                    let targets = self.dependency_targets(&m.solution);
                    let mut r = crate::run::compare_project_gates(
                        &project, &m.key, outcome, typed, through, gate_b, hooks, &targets,
                    )
                    .map_err(|e| e.to_string())?;
                    if ledgered_crash.is_none() {
                        crate::ledger::apply_corpus_rules(&ledger, &mut r);
                    }
                    if stripped && gate_b {
                        let i = annotation_instances(&m.dir, &pkgs, &r, ledgered_crash.is_some());
                        annotations.checked += i.checked;
                        annotations.skipped += i.skipped;
                        annotations.failed.extend(i.failed.iter().cloned());
                        annotations.grouped.extend(i.grouped.iter().cloned());
                        r.mismatches.extend(i.failed);
                        r.unjudged.extend(i.grouped);
                    }
                    Ok(r)
                }
            };
            let report = report.map(|mut r| {
                if let Some((id, why)) = &ledgered_crash {
                    // Every module is "oracle excluded" by the crash: one firing instead.
                    r.not_comparable.retain(|l| !l.contains("oracle-failure"));
                    r.ledger_fired.push(format!("{id}: {why}"));
                }
                r
            });
            tally.absorb(&m.key, report);
        }
        let mut out = tally.listing();
        // Every exemption, listed and counted: a rule's reach is part of the result.
        let mut fired: BTreeMap<&str, usize> = BTreeMap::new();
        for l in &tally.ledger_fired {
            out.push_str(&format!("LEDGER {l}\n"));
            *fired.entry(l.split(':').next().unwrap_or("")).or_default() += 1;
        }
        if stripped && gate_b {
            out.push_str(&format!(
                "annotation check: {} types against the pristine ones ({} skipped), {} less general, {} less general in a recursive group (unjudged)\n",
                annotations.checked,
                annotations.skipped,
                annotations.failed.len(),
                annotations.grouped.len()
            ));
        }
        for (id, n) in &fired {
            out.push_str(&format!(
                "ledger {id}: fired {n} time{}\n",
                if *n == 1 { "" } else { "s" }
            ));
        }
        out.push_str(&format!(
            "corpus check through {}: {} members, {} modules match, {} mismatches, {} internal errors, {} not compared, {} unjudged ({} rejections differ in first-error position)\n",
            through.as_str(),
            tally.cases,
            tally.matched,
            tally.mismatches.len(),
            tally.internal.len(),
            tally.not_comparable.len(),
            tally.unjudged.len(),
            tally.first_error_differs,
        ));
        Ok((out, tally.exit_code()))
    }

    /// The operator functions of a member's dependencies, from the artifact store
    /// (`artifacts/author/project/version/*.dat`): a package's own `infix` declarations do not
    /// depend on its dependencies' versions, so any stored build of the version serves.
    fn dependency_targets(&self, solution: &[(String, String)]) -> BTreeSet<String> {
        let dats = solution.iter().filter_map(|(n, v)| {
            let dir = self.cache.join("artifacts").join(n).join(v);
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "dat"))
                .collect();
            files.sort();
            let dat = std::fs::read(files.first()?).ok()?;
            Some((n.as_str(), dat))
        });
        crate::run::dependency_targets(dats)
    }

    /// Every included member with its sources' directory, its module paths, and its cached
    /// oracle outcome (`None` when it was never built).
    pub fn members(&self) -> Result<Vec<Member>, String> {
        self.members_with(Variant::Pristine, None)
    }

    /// [`Corpus::members`], with the outcomes of the `verdicts` build and, when given, of the
    /// `types` build.
    pub fn members_with(
        &self,
        verdicts: Variant,
        types: Option<Variant>,
    ) -> Result<Vec<Member>, String> {
        let m = self.load()?;
        let mut out = Vec::new();
        for (k, e) in m.packages.iter().chain(m.projects.iter()) {
            if !e.included() {
                continue;
            }
            let dir = self.member_dir(k, e);
            let modules = module_paths(&dir)?;
            let extra = key_extra(&m.snapshot_sha256, e);
            let outcome =
                self.oracle.cached(&dir, verdicts, &modules, &extra).map_err(|e| e.to_string())?;
            let typed = match types {
                Some(v) => {
                    let mut typed =
                        self.oracle.cached(&dir, v, &modules, &extra).map_err(|e| e.to_string())?;
                    // D12's fallback: interfaces from the builds rewriting one module each.
                    if let (Some(t), Some(p)) = (typed.as_mut(), outcome.as_ref()) {
                        for path in missing_interfaces(&dir, &modules, p, t) {
                            let alone = self
                                .oracle
                                .cached_only(&dir, v, &modules, &extra, Some(&path))
                                .map_err(|e| e.to_string())?;
                            let name = module_name(&dir, &path);
                            let elmi = crate::oracle::elmi_name(&name);
                            if let Some(bytes) = alone.and_then(|mut a| a.elmi.remove(&elmi)) {
                                t.elmi.insert(elmi, bytes);
                            }
                        }
                    }
                    typed
                }
                None => None,
            };
            let solution = e
                .deps
                .iter()
                .filter_map(|d| d.split_once('@').map(|(n, v)| (n.to_owned(), v.to_owned())))
                .collect();
            // A recorded crash counts only for the bytes it was recorded on.
            let crash = match e.fields.get(&format!("{}-crash", verdicts.name())) {
                Some(c) if outcome.is_none() => {
                    let key = self
                        .oracle
                        .input_key(&dir, verdicts, &modules, &extra)
                        .map_err(|e| e.to_string())?;
                    c.strip_prefix(&key).and_then(|w| w.strip_prefix(' ')).map(str::to_owned)
                }
                _ => None,
            };
            out.push(Member { key: k.clone(), dir, modules, outcome, typed, crash, solution });
        }
        Ok(out)
    }

    /// `report`: the yield.
    pub fn report(&self) -> Result<String, String> {
        let m = self.load()?;
        let mut by_reason: BTreeMap<String, usize> = BTreeMap::new();
        let (mut included, mut modules, mut lines) = (0usize, 0usize, 0usize);
        let (mut defs, mut unannotated) = (0usize, 0usize);
        for (k, e) in m.packages.iter().chain(m.projects.iter()) {
            if e.included() {
                included += 1;
                let dir = self.member_dir(k, e);
                let opts = parse_options_of(&dir);
                for path in module_paths(&dir).unwrap_or_default() {
                    modules += 1;
                    let Ok(bytes) = std::fs::read(dir.join(&path)) else { continue };
                    lines += bytes.iter().filter(|&&c| c == b'\n').count();
                    let (d, u) = top_level_definitions(bytes, opts);
                    defs += d;
                    unannotated += u;
                }
            } else {
                let r = e.reason.clone().unwrap_or_default();
                let class = r.split(':').next().unwrap_or("").to_owned();
                *by_reason.entry(class).or_default() += 1;
            }
        }
        let total = m.packages.len() + m.projects.len();
        let mut out = format!(
            "corpus: {included} of {total} members included ({:.1}%), {modules} modules, {lines} lines\n",
            100.0 * included as f64 / total.max(1) as f64
        );
        for (r, n) in by_reason {
            out.push_str(&format!("  excluded {r}: {n}\n"));
        }
        out.push_str(&format!(
            "  top-level definitions: {defs}, unannotated: {unannotated} ({:.1}%)\n",
            100.0 * unannotated as f64 / defs.max(1) as f64
        ));
        Ok(out)
    }
}

/// The parse options of the sources at `dir`: from the package name its own `elm.json`
/// declares, or `app` (the loader's rule).
pub fn parse_options_of(dir: &Path) -> nuni_syntax::ParseOptions {
    let name = std::fs::read_to_string(dir.join("elm.json"))
        .ok()
        .and_then(|t| nuni_elm_project::parse_elm_json(&t).ok())
        .and_then(|e| e.name)
        .unwrap_or_else(|| "app".to_owned());
    nuni_driver::parse_options(&name)
}

/// The top-level value definitions of a module, and how many have no type annotation.
fn top_level_definitions(bytes: Vec<u8>, opts: nuni_syntax::ParseOptions) -> (usize, usize) {
    use nuni_syntax::SyntaxKind;
    let Ok(text) = nuni_syntax::SourceText::new(bytes) else { return (0, 0) };
    let file = nuni_base::FileId(0);
    let (tree, _) = nuni_syntax::parse(nuni_syntax::lex(&text, file), file, opts);
    let root = tree.root();
    let decls: Vec<_> = tree
        .children(root)
        .into_iter()
        .filter(|&c| tree.node(c).kind == SyntaxKind::ValueDecl)
        .collect();
    let bare = decls
        .iter()
        .filter(|&&d| {
            !tree.children(d).into_iter().any(|c| tree.node(c).kind == SyntaxKind::Annotation)
        })
        .count();
    (decls.len(), bare)
}

/// Whether any module of the package at `dir` contains a GLSL block (the lexer's `Glsl` token,
/// so `[glsl|` in comments and strings does not count).
fn uses_glsl(dir: &Path) -> bool {
    module_paths(dir)
        .unwrap_or_default()
        .iter()
        .any(|p| std::fs::read(dir.join(p)).is_ok_and(|b| has_glsl_block(&b)))
}

/// Whether Elm source contains a GLSL block, by the lexer's rules.
fn has_glsl_block(b: &[u8]) -> bool {
    nuni_syntax::SourceText::new(b.to_vec()).is_ok_and(|text| {
        nuni_syntax::lex(&text, nuni_base::FileId(0))
            .tokens
            .sig_kind
            .contains(&nuni_syntax::TokenKind::Glsl)
    })
}

/// Fetches exactly `commit` of `repo` into `dest` (git verifies the commit hash).
fn git_fetch(repo: &str, commit: &str, dest: &Path) -> Result<(), String> {
    crate::oracle::stage_then_publish(dest, |staged| {
        std::fs::create_dir_all(staged).map_err(|e| e.to_string())?;
        let git = |args: &[&str]| -> Result<(), String> {
            let st = std::process::Command::new("git")
                .args(args)
                .current_dir(staged)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map_err(|e| format!("git: {e}"))?;
            if st.success() { Ok(()) } else { Err(format!("git {} failed for {repo}", args[0])) }
        };
        git(&["init", "-q"])?;
        git(&["fetch", "-q", "--depth", "1", &format!("https://github.com/{repo}"), commit])?;
        git(&["checkout", "-q", "FETCH_HEAD"])?;
        let _ = std::fs::remove_dir_all(staged.join(".git"));
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_holds_few_results_however_slow_the_consumer() {
        // Cached oracle outcomes come back at once while each comparison is slow: results
        // must wait in a bounded queue, not pile up (a fresh-seed run was OOM-killed at 6 GiB).
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (live, peak) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let items: Vec<usize> = (0..400).collect();
        parallel(
            &items,
            4,
            |_| {
                let n = live.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(n, Ordering::SeqCst);
            },
            |_, ()| {
                std::thread::sleep(std::time::Duration::from_micros(200));
                live.fetch_sub(1, Ordering::SeqCst);
            },
        );
        // Each worker holds one result and the queue a few: never most of the 400.
        assert!(
            peak.load(Ordering::SeqCst) <= 12,
            "{} results in flight",
            peak.load(Ordering::SeqCst)
        );
    }

    #[test]
    fn keys_round_trip() {
        let (p, v) = parse_key("elm/core@1.0.5").unwrap();
        assert_eq!(key(&p, v), "elm/core@1.0.5");
        assert!(parse_key("elm/core").is_none());
    }

    #[test]
    fn package_roots_join_dependencies_and_test_dependencies() {
        let j: serde_json::Value = serde_json::from_str(
            r#"{"dependencies":{"elm/core":"1.0.0 <= v < 2.0.0"},"test-dependencies":{"elm-explorations/test":"2.0.0 <= v < 3.0.0"}}"#,
        )
        .unwrap();
        assert_eq!(package_roots(&j).unwrap().len(), 2);
        let dup: serde_json::Value = serde_json::from_str(
            r#"{"dependencies":{"elm/core":"1.0.0 <= v < 2.0.0"},"test-dependencies":{"elm/core":"1.0.0 <= v < 2.0.0"}}"#,
        )
        .unwrap();
        assert!(package_roots(&dup).is_err());
    }

    #[test]
    fn glsl_in_strings_and_comments_does_not_count() {
        assert!(has_glsl_block(b"x = [glsl| void main() {} |]"));
        assert!(!has_glsl_block(b"x = \"[glsl|\""));
        assert!(!has_glsl_block(b"-- [glsl|\nx = 1"));
        assert!(!has_glsl_block(b"{-| docs {- [glsl| -} -}\nx = 1"));
        assert!(!has_glsl_block(b"x = \"\"\"\n[glsl|\n\"\"\""));
        assert!(!has_glsl_block(b"x = \"\\\"[glsl|\""));
        assert!(has_glsl_block(b"x = \"a\" ++ [glsl| |]"));
    }

    #[test]
    fn today_is_a_civil_date() {
        let d = today_utc();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"));
    }
}

#[cfg(test)]
mod instance_tests {
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn a_less_general_type_fails_outside_a_group_and_is_unjudged_inside_one() {
        let s = "elm/core:String.String";
        let c = |m: &str, d: &str, t: &str| (m.to_owned(), d.to_owned(), t.to_owned());
        let candidates = [
            c("M", "ok", "t0 -> t0"),
            c("M", "narrow", &format!("{s} -> {s}")),
            c("M", "member", &format!("{s} -> {s}")),
            c("M", "missing", "t0"),
            c("M", "garbled", "-> ->"),
        ];
        let pristine: BTreeMap<String, BTreeMap<String, String>> = [(
            "M".to_owned(),
            ["ok", "narrow", "member", "garbled"]
                .map(|d| (d.to_owned(), "comparable0 -> comparable0".to_owned()))
                .into(),
        )]
        .into();
        let groups: BTreeMap<String, BTreeSet<String>> =
            [("M".to_owned(), ["member".to_owned()].into())].into();
        let no_refs = BTreeMap::new();
        let i = super::judge_instances(&candidates, &pristine, &groups, &no_refs);
        assert_eq!((i.checked, i.skipped), (3, 2));
        assert_eq!(i.failed.len(), 1);
        assert!(i.failed[0].starts_with("M.narrow:"), "{:?}", i.failed);
        assert_eq!(i.grouped.len(), 1);
        assert!(i.grouped[0].starts_with("M.member:"), "{:?}", i.grouped);
        // `narrow` calling the specialized member follows it: unjudged too.
        let refs: crate::run::Refs = [(
            "M".to_owned(),
            [("narrow".to_owned(), vec![("M".to_owned(), "member".to_owned())])].into(),
        )]
        .into();
        let i = super::judge_instances(&candidates, &pristine, &groups, &refs);
        assert!(i.failed.is_empty(), "{:?}", i.failed);
        assert_eq!(i.grouped.len(), 2);
    }
}

#[cfg(test)]
mod fallback_tests {
    use super::missing_interfaces;
    use crate::oracle::Outcome;

    fn outcome(elmi: &[&str]) -> Outcome {
        Outcome {
            exit: 0,
            report: serde_json::Value::Null,
            elmi: elmi.iter().map(|n| ((*n).to_owned(), Vec::new())).collect(),
            elmo: Default::default(),
            cached: true,
        }
    }

    /// D12's per-module fallback rebuilds exactly the modules the pristine build gave an
    /// interface and the rewrite did not, never a file whose header names another module.
    #[test]
    fn the_fallback_takes_modules_that_lost_their_interface() {
        let dir = std::env::temp_dir().join(format!("nuni-fallback-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src/A")).unwrap();
        for (path, header) in [
            ("src/A/B.elm", "A.B"),
            ("src/C.elm", "C"),
            ("src/D.elm", "D"),
            // A stale copy: its header names `C`.
            ("src/Old.elm", "C"),
        ] {
            std::fs::write(
                dir.join(path),
                format!("module {header} exposing (..)\n\n\nx =\n    1\n"),
            )
            .unwrap();
        }
        let modules: Vec<String> =
            ["src/A/B.elm", "src/C.elm", "src/D.elm", "src/Old.elm"].map(String::from).into();
        let pristine = outcome(&["A-B.elmi", "C.elmi", "D.elmi"]);
        let typed = outcome(&["D.elmi"]);
        assert_eq!(
            missing_interfaces(&dir, &modules, &pristine, &typed),
            ["src/A/B.elm", "src/C.elm"]
        );
        // Nothing lost, nothing rebuilt.
        assert!(missing_interfaces(&dir, &modules, &pristine, &pristine).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
