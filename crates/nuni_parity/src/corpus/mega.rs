//! `mega` (architecture: Performance workloads & targets; plan M6): a pinned synthetic
//! application of at least 150,000 lines that the oracle accepts, made of corpus packages
//! vendored as source directories.
//!
//! [`select`] takes packages in manifest order and keeps one when nothing about it conflicts
//! with those already taken: it is not by `elm` or `elm-explorations` (the kernel authors; a
//! package of theirs without kernel code is skipped too, by rule) or a second version; its module names
//! are new; it neither depends on a taken package nor is one's dependency (a vendored package
//! must not also be a dependency); its dependency ranges intersect the others'; the merged
//! ranges solve; and no solved dependency exposes a module a vendored package defines. It
//! stops at the line target. Selection is a pure function of the candidates, the solver and
//! the packages dropped so far, so two setups over one snapshot build the same `mega`.
//!
//! [`Corpus::build_mega`] then has elm 0.19.1 build it. A failure that names a module drops
//! that module's package and selects again (the rest of the selection refills past the
//! target); one that names none is a setup error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::registry::Version;
use super::solver::{self, Constraint};
use super::stage::Home;
use super::{Corpus, MetaOutlines, fetch, key, module_paths, parse_key};
use crate::elmbin::PkgName;
use crate::oracle::{RunSpec, Variant, sha256_hex};

/// The line target.
pub const TARGET_LINES: usize = 150_000;

/// More drops than this is a setup error.
pub const MAX_DROPS: usize = 20;

/// A package that may be vendored.
#[derive(Clone, Debug)]
pub struct Candidate {
    /// `author/project@version`.
    pub key: String,
    /// The package.
    pub pkg: PkgName,
    /// Its module names.
    pub modules: Vec<String>,
    /// Its lines.
    pub lines: usize,
    /// Its `dependencies`.
    pub deps: BTreeMap<PkgName, Constraint>,
}

/// What [`select`] picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Indices into the candidates, in order.
    pub taken: Vec<usize>,
    /// The solved dependencies (the application's direct and indirect ones).
    pub solution: BTreeMap<PkgName, Version>,
    /// The direct dependencies: every vendored package's, plus elm/core and elm/json.
    pub direct: BTreeSet<PkgName>,
    /// The vendored lines.
    pub lines: usize,
}

/// Every application depends on these (Elm requires elm/core; nuni, like Elm's own
/// `elm init`, elm/json).
fn required() -> [(PkgName, Constraint); 2] {
    let any = Constraint::parse("1.0.0 <= v < 2.0.0").expect("a constraint");
    let pkg = |s: &str| super::registry::parse_pkg(s).expect("a package");
    [(pkg("elm/core"), any), (pkg("elm/json"), any)]
}

fn kernel(p: &PkgName) -> bool {
    p.author == "elm" || p.author == "elm-explorations"
}

/// Dependency roots, and what solving them gives.
type Roots = BTreeMap<PkgName, Constraint>;
type Solution = BTreeMap<PkgName, Version>;

/// Picks packages until `target` lines, skipping `dropped` keys. `solve` solves merged roots
/// (`None`: no solution); `exposed` names a solved package's exposed modules.
pub fn select(
    candidates: &[Candidate],
    target: usize,
    dropped: &BTreeSet<String>,
    solve: &mut dyn FnMut(&Roots) -> Option<Solution>,
    exposed: &mut dyn FnMut(&PkgName, Version) -> Vec<String>,
) -> Selection {
    let mut sel = Selection {
        taken: Vec::new(),
        solution: BTreeMap::new(),
        direct: BTreeSet::new(),
        lines: 0,
    };
    let mut roots: BTreeMap<PkgName, Constraint> = required().into_iter().collect();
    let mut names: BTreeSet<&str> = BTreeSet::new();
    let mut vendored: BTreeSet<&PkgName> = BTreeSet::new();
    for (i, c) in candidates.iter().enumerate() {
        if sel.lines >= target {
            break;
        }
        if dropped.contains(&c.key)
            || kernel(&c.pkg)
            || vendored.contains(&c.pkg)
            || c.modules.iter().any(|m| names.contains(m.as_str()))
            || c.deps.keys().any(|d| vendored.contains(d))
            || roots.contains_key(&c.pkg)
        {
            continue;
        }
        let mut merged = roots.clone();
        let mut fits = true;
        for (d, r) in &c.deps {
            match merged.get(d).map(|m| m.intersect(r)) {
                Some(None) => fits = false,
                Some(Some(both)) => {
                    merged.insert(d.clone(), both);
                }
                None => {
                    merged.insert(d.clone(), *r);
                }
            }
        }
        if !fits {
            continue;
        }
        let Some(solution) = solve(&merged) else { continue };
        // A vendored package must never also be solved as a dependency, and no dependency
        // may expose a module a vendored package defines (Elm: an ambiguous import).
        if solution.keys().any(|p| *p == c.pkg || vendored.contains(p)) {
            continue;
        }
        let mine: BTreeSet<&str> =
            names.iter().copied().chain(c.modules.iter().map(String::as_str)).collect();
        let clash = merged
            .keys()
            .filter_map(|d| solution.get(d).map(|v| (d, *v)))
            .any(|(d, v)| exposed(d, v).iter().any(|m| mine.contains(m.as_str())));
        if clash {
            continue;
        }
        roots = merged;
        names.extend(c.modules.iter().map(String::as_str));
        vendored.insert(&c.pkg);
        sel.taken.push(i);
        sel.lines += c.lines;
        sel.solution = solution;
    }
    sel.direct = roots.into_keys().collect();
    sel
}

/// Where a vendored package's sources go inside `mega`.
fn vendor_dir(p: &PkgName) -> String {
    format!("vendor/{}__{}", p.author, p.project)
}

/// The package a reported path of `mega` belongs to.
fn package_of_path<'a>(taken: &[&'a Candidate], path: &str) -> Option<&'a Candidate> {
    taken.iter().copied().find(|c| path.contains(&format!("{}/", vendor_dir(&c.pkg))))
}

/// The hash of a built `mega`: every file but the marker, by path then content.
pub fn tree_hash(dir: &Path) -> Result<String, String> {
    fn walk(root: &Path, d: &Path, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
        for e in std::fs::read_dir(d)? {
            let p = e?.path();
            if p.is_dir() {
                walk(root, &p, out)?;
            } else {
                let rel = p.strip_prefix(root).expect("under root").to_string_lossy().into_owned();
                if !rel.starts_with('.') {
                    out.push((rel, p));
                }
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, dir, &mut files).map_err(|e| format!("{}: {e}", dir.display()))?;
    files.sort();
    let mut all = Vec::new();
    for (rel, p) in files {
        all.extend_from_slice(rel.as_bytes());
        all.push(0);
        let bytes = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        all.extend_from_slice(sha256_hex(&bytes).as_bytes());
        all.push(b'\n');
    }
    Ok(sha256_hex(&all))
}

/// A built `mega`, before it is published.
pub struct Built {
    /// Its solution, `author/project@version`.
    pub deps: Vec<String>,
    /// The packages dropped on the way, with the error that dropped each.
    pub dropped: Vec<(String, String)>,
    /// Its vendored lines.
    pub lines: usize,
}

impl Corpus {
    /// The candidates: every included package version the oracle built, in manifest order,
    /// with its module names and lines.
    fn mega_candidates(&self) -> Result<Vec<(Candidate, PathBuf)>, String> {
        let meta = self.meta();
        let mut out = Vec::new();
        for m in self.members()? {
            let built = m.outcome.as_ref().is_some_and(|o| o.report.get("type").is_none());
            let Some((pkg, v)) = parse_key(&m.key) else { continue };
            if !built || kernel(&pkg) {
                continue;
            }
            let outline = solver::outline_of(&meta.elm_json(&pkg, v)?)?;
            let mut lines = 0;
            let mut modules = Vec::new();
            for f in &m.modules {
                let bytes = std::fs::read(m.dir.join(f)).map_err(|e| format!("{f}: {e}"))?;
                lines += bytes.iter().filter(|&&b| b == b'\n').count();
                let name = f.strip_prefix("src/").unwrap_or(f).trim_end_matches(".elm");
                modules.push(name.replace('/', "."));
            }
            out.push((
                Candidate { key: m.key.clone(), pkg, modules, lines, deps: outline.deps },
                m.dir,
            ));
        }
        Ok(out)
    }

    /// Builds `mega` into `dir` (a fresh stage): selection, then elm 0.19.1 offline in a home
    /// staged with its solution, dropping a package per failure that names one of its modules.
    pub fn build_mega(&self, dir: &Path) -> Result<Built, String> {
        let m = self.load()?;
        let meta = self.meta();
        let reg = self.registry()?;
        let registry_dat = self.registry_dat(&m)?;
        let candidates = self.mega_candidates()?;
        let cands: Vec<Candidate> = candidates.iter().map(|(c, _)| c.clone()).collect();
        let mut dropped: BTreeSet<String> = BTreeSet::new();
        let mut why: Vec<(String, String)> = Vec::new();
        loop {
            let mut solve = |roots: &BTreeMap<PkgName, Constraint>| {
                solver::solve(&reg, &mut MetaOutlines(&meta), roots).ok()
            };
            let mut exposed = |p: &PkgName, v: Version| -> Vec<String> {
                meta.elm_json(p, v).map(|j| exposed_modules(&j)).unwrap_or_default()
            };
            let sel = select(&cands, TARGET_LINES, &dropped, &mut solve, &mut exposed);
            if sel.lines < TARGET_LINES {
                return Err(format!(
                    "mega: only {} lines selectable (dropped: {dropped:?})",
                    sel.lines
                ));
            }
            let taken: Vec<&Candidate> = sel.taken.iter().map(|&i| &cands[i]).collect();
            // Lay it out: each package's `src` under `vendor/`, and the application elm.json.
            let _ = std::fs::remove_dir_all(dir.join("vendor"));
            let mut dirs = Vec::new();
            for &i in &sel.taken {
                let (c, src) = &candidates[i];
                let to = dir.join(vendor_dir(&c.pkg));
                for f in module_paths(src)? {
                    let target = to.join(&f);
                    std::fs::create_dir_all(target.parent().expect("a parent"))
                        .map_err(|e| format!("{}: {e}", target.display()))?;
                    std::fs::copy(src.join(&f), &target).map_err(|e| format!("{f}: {e}"))?;
                }
                dirs.push(format!("{}/src", vendor_dir(&c.pkg)));
            }
            let exact =
                |pred: &dyn Fn(&PkgName) -> bool| -> serde_json::Map<String, serde_json::Value> {
                    sel.solution
                        .iter()
                        .filter(|(p, _)| pred(p))
                        .map(|(p, v)| (format!("{}/{}", p.author, p.project), v.to_string().into()))
                        .collect()
                };
            let json = serde_json::json!({
                "type": "application",
                "source-directories": dirs,
                "elm-version": "0.19.1",
                "dependencies": {
                    "direct": exact(&|p| sel.direct.contains(p)),
                    "indirect": exact(&|p| !sel.direct.contains(p)),
                },
                "test-dependencies": { "direct": {}, "indirect": {} },
            });
            fetch::write_atomic(
                &dir.join("elm.json"),
                serde_json::to_string_pretty(&json).expect("JSON").as_bytes(),
            )?;
            let deps: Vec<String> = sel.solution.iter().map(|(p, v)| key(p, *v)).collect();
            let home = Home::create(
                &self.cache.join("homes"),
                &self.cache,
                &self.cache.join("artifacts"),
                &registry_dat,
                "mega",
                self.staged(&meta, &deps)?,
            )?;
            let modules = module_paths(dir)?;
            let extra = format!("mega {}", deps.join(" "));
            let spec =
                RunSpec { elm_home: Some(&home.dir), key_extra: &extra, ..RunSpec::default() };
            let outcome = self
                .oracle
                .run_with(dir, Variant::Pristine, &modules, &spec)
                .map_err(|e| format!("mega: elm 0.19.1: {e}"))?;
            let r = &outcome.report;
            match r.get("type").and_then(|t| t.as_str()) {
                None => {
                    return Ok(Built { deps, dropped: why, lines: sel.lines });
                }
                Some("compile-errors") => {
                    let path = r["errors"][0]["path"].as_str().unwrap_or("");
                    let Some(c) = package_of_path(&taken, path) else {
                        return Err(format!(
                            "mega: elm 0.19.1 rejected {path:?}, in no vendored package"
                        ));
                    };
                    let title = r["errors"][0]["problems"][0]["title"].as_str().unwrap_or("");
                    why.push((c.key.clone(), format!("{path}: {title}")));
                    dropped.insert(c.key.clone());
                    if dropped.len() > MAX_DROPS {
                        return Err(format!("mega: more than {MAX_DROPS} drops: {why:?}"));
                    }
                }
                Some(t) => {
                    // A project-level report may still name a module's file.
                    let path = r["path"].as_str().unwrap_or("");
                    if let Some(c) = package_of_path(&taken, path) {
                        why.push((c.key.clone(), format!("{path}: {t}")));
                        dropped.insert(c.key.clone());
                        if dropped.len() > MAX_DROPS {
                            return Err(format!("mega: more than {MAX_DROPS} drops: {why:?}"));
                        }
                        continue;
                    }
                    return Err(format!(
                        "mega: elm 0.19.1 failed with {t} (no module named): {}",
                        serde_json::to_string(r).unwrap_or_default()
                    ));
                }
            }
        }
    }
}

/// A package `elm.json`'s exposed modules (a list, or lists under headings).
fn exposed_modules(json: &serde_json::Value) -> Vec<String> {
    match &json["exposed-modules"] {
        serde_json::Value::Array(a) => {
            a.iter().filter_map(|m| m.as_str().map(str::to_owned)).collect()
        }
        serde_json::Value::Object(o) => o
            .values()
            .filter_map(|v| v.as_array())
            .flatten()
            .filter_map(|m| m.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::registry::parse_pkg;

    fn cand(key: &str, modules: &[&str], lines: usize, deps: &[(&str, &str)]) -> Candidate {
        let (p, _) = key.split_once('@').unwrap();
        Candidate {
            key: key.into(),
            pkg: parse_pkg(p).unwrap(),
            modules: modules.iter().map(|m| (*m).to_owned()).collect(),
            lines,
            deps: deps
                .iter()
                .map(|(p, c)| (parse_pkg(p).unwrap(), Constraint::parse(c).unwrap()))
                .collect(),
        }
    }

    /// A solver over a fixed table: each package's one version; `bad` has none.
    fn solve(roots: &BTreeMap<PkgName, Constraint>) -> Option<BTreeMap<PkgName, Version>> {
        let mut out = BTreeMap::new();
        for (p, c) in roots {
            let v = match p.project.as_str() {
                "bad" => return None,
                "old" => Version(1, 0, 0),
                _ => Version(1, 5, 0),
            };
            if !c.satisfies(v) {
                return None;
            }
            out.insert(p.clone(), v);
        }
        Some(out)
    }

    fn exposed(p: &PkgName, _: Version) -> Vec<String> {
        if p.project == "ui" { vec!["Ui.Button".into()] } else { Vec::new() }
    }

    fn run(cands: &[Candidate], target: usize, dropped: &[&str]) -> Vec<String> {
        let dropped: BTreeSet<String> = dropped.iter().map(|d| (*d).to_owned()).collect();
        let s = select(cands, target, &dropped, &mut solve, &mut exposed);
        s.taken.iter().map(|&i| cands[i].key.clone()).collect()
    }

    #[test]
    fn selection_skips_every_conflict_and_stops_at_the_target() {
        let any = "1.0.0 <= v < 2.0.0";
        let cands = [
            cand("elm/core@1.0.5", &["Basics"], 100, &[]),
            cand("a/one@1.0.0", &["One"], 10, &[]),
            cand("a/one@0.9.0", &["OneOld"], 10, &[]),
            cand("b/dup@1.0.0", &["One"], 10, &[]),
            cand("c/user@1.0.0", &["User"], 10, &[("a/one", any)]),
            cand("d/narrow@1.0.0", &["Narrow"], 10, &[("x/lib", "1.6.0 <= v < 2.0.0")]),
            cand("e/unsolvable@1.0.0", &["Unsolvable"], 10, &[("x/bad", any)]),
            cand("f/clash@1.0.0", &["Ui.Button"], 10, &[("x/ui", any)]),
            cand("g/fine@1.0.0", &["Fine"], 10, &[("x/lib", any)]),
            cand("h/late@1.0.0", &["Late"], 10, &[]),
            cand("i/after@1.0.0", &["After"], 10, &[]),
        ];
        // Kernel, second version, module clash, depends on vendored, no version in range, no
        // solution, a dependency exposing a vendored module: skipped. 30 lines stops it.
        assert_eq!(run(&cands, 30, &[]), ["a/one@1.0.0", "g/fine@1.0.0", "h/late@1.0.0"]);
        // Ranges that share no version with those taken: skipped before any solving (the
        // table solver would accept `x/lib` at 1.0.0 <= v < 1.2.0 alone).
        let disjoint = [
            cand("a/one@1.0.0", &["One"], 10, &[("x/lib", "1.0.0 <= v < 1.2.0")]),
            cand("b/two@1.0.0", &["Two"], 10, &[("x/lib", "1.3.0 <= v < 2.0.0")]),
            cand("c/three@1.0.0", &["Three"], 10, &[]),
        ];
        let mut never = |_: &Roots| -> Option<Solution> { Some(BTreeMap::new()) };
        let s = select(&disjoint, 100, &BTreeSet::new(), &mut never, &mut exposed);
        let keys: Vec<&str> = s.taken.iter().map(|&i| disjoint[i].key.as_str()).collect();
        assert_eq!(keys, ["a/one@1.0.0", "c/three@1.0.0"]);
        // A drop resumes in the same order and refills to the target.
        assert_eq!(
            run(&cands, 30, &["g/fine@1.0.0"]),
            ["a/one@1.0.0", "h/late@1.0.0", "i/after@1.0.0"]
        );
        // Deterministic: the same inputs give the same selection.
        assert_eq!(run(&cands, 30, &[]), run(&cands, 30, &[]));
    }

    #[test]
    fn a_package_that_another_needs_is_never_vendored() {
        let any = "1.0.0 <= v < 2.0.0";
        let cands = [
            cand("c/user@1.0.0", &["User"], 10, &[("a/one", any)]),
            cand("a/one@1.0.0", &["One"], 10, &[]),
            cand("z/last@1.0.0", &["Last"], 10, &[]),
        ];
        // `a/one` is c/user's dependency, so vendoring it too would define its modules twice.
        assert_eq!(run(&cands, 100, &[]), ["c/user@1.0.0", "z/last@1.0.0"]);
    }

    #[test]
    fn reported_paths_map_to_their_package() {
        let a = cand("a/one@1.0.0", &["One"], 1, &[]);
        let b = cand("a/one-two@1.0.0", &["Two"], 1, &[]);
        let taken = [&a, &b];
        let at = |p: &str| package_of_path(&taken, p).map(|c| c.key.clone());
        assert_eq!(at("/w/vendor/a__one-two/src/Two.elm").as_deref(), Some("a/one-two@1.0.0"));
        assert_eq!(at("/w/vendor/a__one/src/One.elm").as_deref(), Some("a/one@1.0.0"));
        assert_eq!(at("/w/src/Main.elm"), None);
    }

    #[test]
    fn exposed_modules_read_both_forms() {
        let flat = serde_json::json!({ "exposed-modules": ["A", "B"] });
        let grouped = serde_json::json!({ "exposed-modules": { "One": ["A"], "Two": ["B"] } });
        assert_eq!(exposed_modules(&flat), ["A", "B"]);
        let mut g = exposed_modules(&grouped);
        g.sort();
        assert_eq!(g, ["A", "B"]);
    }

    #[test]
    fn the_tree_hash_covers_paths_and_contents_but_not_the_marker() {
        let root = std::env::temp_dir().join(format!("nuni-mega-hash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("vendor/a__b/src")).unwrap();
        std::fs::write(root.join("elm.json"), "{}").unwrap();
        std::fs::write(root.join("vendor/a__b/src/A.elm"), "module A exposing (..)").unwrap();
        let h = tree_hash(&root).unwrap();
        std::fs::write(root.join(".bench-complete"), "snap").unwrap();
        assert_eq!(tree_hash(&root).unwrap(), h, "the marker is not part of mega");
        std::fs::write(root.join("vendor/a__b/src/A.elm"), "module A exposing (x)").unwrap();
        assert_ne!(tree_hash(&root).unwrap(), h, "contents count");
        std::fs::write(root.join("vendor/a__b/src/A.elm"), "module A exposing (..)").unwrap();
        std::fs::rename(root.join("vendor/a__b/src/A.elm"), root.join("vendor/a__b/src/B.elm"))
            .unwrap();
        assert_ne!(tree_hash(&root).unwrap(), h, "paths count");
        let _ = std::fs::remove_dir_all(&root);
    }
}
