//! Parity scaffolding: reads an Elm project from disk into a [`nuni_driver::Project`].
//!
//! It reads `elm.json` (with a small std-only JSON reader), walks the `source-directories`
//! for `.elm` files, and names each module after its path (`src/A/B.elm` is `A.B`).
//! [`load_with`] also loads the dependencies, as sources, from a packages root laid out
//! `author/project/version/{elm.json,src}` (`$ELM_HOME/0.19.1/packages`, or the corpus source
//! cache). This crate is marked for removal once nuni has its own project format; no frontend
//! crate may depend on it.

pub mod json;

use std::path::{Path, PathBuf};

use nuni_driver::{ModuleSource, Package, Project};

/// Why a project could not be loaded.
#[derive(Debug)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

/// An application or package as `elm.json` describes it.
#[derive(Clone, Debug)]
pub struct ElmJson {
    /// `"application"` or `"package"`.
    pub kind: String,
    /// Source directories, relative to the project root (`["src"]` for packages).
    pub source_dirs: Vec<String>,
    /// Direct dependencies as `(name, version or range)`.
    pub dependencies: Vec<(String, String)>,
    /// An application's indirect dependencies, `(name, version)` (empty for a package).
    pub indirect: Vec<(String, String)>,
    /// A package's exposed modules, in order (labelled groups flattened); empty for an
    /// application.
    pub exposed: Vec<String>,
    /// A package's `author/project` name (`None` for an application).
    pub name: Option<String>,
}

/// Parses `elm.json` text.
pub fn parse_elm_json(text: &str) -> Result<ElmJson, LoadError> {
    let v = json::parse(text).map_err(|e| LoadError(format!("elm.json: {e}")))?;
    let kind = v
        .get("type")
        .and_then(json::Value::as_str)
        .ok_or_else(|| LoadError("elm.json: missing \"type\"".into()))?
        .to_owned();
    let source_dirs = match kind.as_str() {
        "application" => v
            .get("source-directories")
            .and_then(json::Value::as_array)
            .ok_or_else(|| LoadError("elm.json: missing \"source-directories\"".into()))?
            .iter()
            .filter_map(|d| d.as_str().map(str::to_owned))
            .collect(),
        "package" => vec!["src".to_owned()],
        other => return Err(LoadError(format!("elm.json: unknown project type {other:?}"))),
    };
    let deps = v.get("dependencies");
    let direct = match kind.as_str() {
        "application" => deps.and_then(|d| d.get("direct")),
        _ => deps,
    };
    let pairs = |o: Option<&json::Value>| -> Vec<(String, String)> {
        o.and_then(json::Value::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                    .collect()
            })
            .unwrap_or_default()
    };
    let dependencies = pairs(direct);
    let indirect = match kind.as_str() {
        "application" => pairs(deps.and_then(|d| d.get("indirect"))),
        _ => Vec::new(),
    };
    // `exposed-modules` is a list, or an object of labelled lists (`Elm/Package.hs`).
    let exposed = match v.get("exposed-modules") {
        Some(json::Value::Array(a)) => {
            a.iter().filter_map(|m| m.as_str().map(str::to_owned)).collect()
        }
        Some(json::Value::Object(groups)) => groups
            .iter()
            .flat_map(|(_, l)| l.as_array().unwrap_or(&[]))
            .filter_map(|m| m.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let name = match kind.as_str() {
        "package" => Some(
            v.get("name")
                .and_then(json::Value::as_str)
                .filter(|n| n.contains('/'))
                .ok_or_else(|| {
                    LoadError("elm.json: a package needs \"name\": \"author/project\"".into())
                })?
                .to_owned(),
        ),
        _ => None,
    };
    Ok(ElmJson { kind, source_dirs, dependencies, indirect, exposed, name })
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if e.file_type()?.is_dir() {
            if p.file_name().is_some_and(|n| n != "elm-stuff") {
                walk(&p, out)?;
            }
        } else if p.extension().is_some_and(|x| x == "elm") {
            out.push(p);
        }
    }
    Ok(())
}

/// The module name a path implies, relative to its source directory: `A/B.elm` is `A.B`.
pub fn module_name(rel: &Path) -> Option<String> {
    let stem = rel.with_extension("");
    let parts: Option<Vec<&str>> = stem.components().map(|c| c.as_os_str().to_str()).collect();
    Some(parts?.join("."))
}

/// Whether every component of `rel` (a path under a source directory) is an upper name, so
/// the file is a module Elm can build (`A/B.elm`); other `.elm` files (templates, scripts) are
/// not part of the project.
pub fn is_module_path(rel: &Path) -> bool {
    let stem = rel.with_extension("");
    rel.extension().is_some_and(|e| e == "elm")
        && stem
            .components()
            .all(|c| c.as_os_str().to_str().is_some_and(nuni_syntax::unicode::is_upper_name))
}

/// Where dependency sources come from.
#[derive(Clone, Copy, Debug)]
pub struct Packages<'a> {
    /// A directory laid out `author/project/version/{elm.json,src}`.
    pub root: &'a Path,
    /// Exact `(name, version)` for every package of the solution; `None` takes an
    /// application's from its `elm.json`, and for a package the newest version under `root`
    /// that satisfies every constraint on it.
    pub solution: Option<&'a [(String, String)]>,
}

/// The exact dependency versions of the project at `dir` (`Packages::solution`, else an
/// application's `elm.json`, else the newest versions under the packages root), sorted by
/// name: the packages [`load_with`] loads.
pub fn solve(dir: &Path, pkgs: &Packages<'_>) -> Result<Vec<(String, Version)>, LoadError> {
    solution_of(&read_elm_json(dir)?, pkgs)
}

fn solution_of(elm: &ElmJson, pkgs: &Packages<'_>) -> Result<Vec<(String, Version)>, LoadError> {
    let parse = |n: &String, v: &String| {
        Ok((
            n.clone(),
            Version::parse(v).ok_or_else(|| LoadError(format!("{n}: bad version {v:?}")))?,
        ))
    };
    let mut solution: Vec<(String, Version)> = match pkgs.solution {
        Some(s) => s.iter().map(|(n, v)| parse(n, v)).collect::<Result<_, LoadError>>()?,
        None if elm.kind == "application" => elm
            .dependencies
            .iter()
            .chain(&elm.indirect)
            .map(|(n, v)| parse(n, v))
            .collect::<Result<_, LoadError>>()?,
        None => newest_solution(pkgs.root, &elm.dependencies)?,
    };
    solution.sort();
    solution.dedup();
    Ok(solution)
}

/// Loads the project at `dir` with its dependencies (milestone 3): the root package first,
/// then one [`Package`] per dependency in name order, each with its exposed modules, kernel
/// modules (`src/Elm/Kernel/*.js`), direct dependencies and every module under `src/`. Also
/// returns each root module's path relative to `dir` (`src/A/B.elm`, with `/` separators), in
/// the order of the root package's modules.
pub fn load_with(dir: &Path, pkgs: &Packages<'_>) -> Result<(Project, Vec<String>), LoadError> {
    let elm = read_elm_json(dir)?;
    required_dependencies(&elm).map_err(|e| at_file(dir, e))?;
    let (modules, paths) = read_modules(dir, &elm.source_dirs)?;
    let solution = solution_of(&elm, pkgs)?;
    let index: std::collections::HashMap<&str, usize> =
        solution.iter().enumerate().map(|(i, (n, _))| (n.as_str(), i + 1)).collect();
    let deps_of = |deps: &[(String, String)]| -> Result<Vec<usize>, LoadError> {
        deps.iter()
            .map(|(n, _)| {
                index
                    .get(n.as_str())
                    .copied()
                    .ok_or_else(|| LoadError(format!("{n} is not in the solution")))
            })
            .collect()
    };
    let name = elm.name.clone().unwrap_or_else(|| "app".to_owned());
    let mut packages = vec![Package {
        direct_deps: deps_of(&elm.dependencies)?,
        exposed: elm.exposed.clone(),
        kernel_modules: kernel_modules(dir),
        modules,
        name,
    }];
    let mut missing = Vec::new();
    for (n, v) in &solution {
        let pdir = pkgs.root.join(n).join(v.to_string());
        if !pdir.is_dir() {
            missing.push(format!("{n} {v}"));
            continue;
        }
        let pjson = read_elm_json(&pdir)?;
        let (modules, _) = read_modules(&pdir, &pjson.source_dirs)?;
        packages.push(Package {
            name: n.clone(),
            direct_deps: deps_of(&pjson.dependencies)?,
            exposed: pjson.exposed,
            kernel_modules: kernel_modules(&pdir),
            modules,
        });
    }
    if !missing.is_empty() {
        return Err(LoadError(format!(
            "missing packages under {}: {}",
            pkgs.root.display(),
            missing.join(", ")
        )));
    }
    Ok((Project { packages, root: 0 }, paths))
}

/// A standalone file as the one module of an application that depends on the newest elm/core
/// under `root` (`nuni dump types`), so its default imports resolve. The driver names the
/// module after its header.
pub fn load_file(bytes: Vec<u8>, root: &Path) -> Result<Project, LoadError> {
    let core = root.join("elm/core");
    let newest = std::fs::read_dir(&core)
        .map_err(|e| LoadError(format!("elm/core is not installed under {}: {e}", root.display())))?
        .flatten()
        .filter_map(|e| Version::parse(e.file_name().to_str()?))
        .max()
        .ok_or_else(|| LoadError(format!("elm/core is not installed under {}", root.display())))?;
    let pdir = core.join(newest.to_string());
    let pjson = read_elm_json(&pdir)?;
    let (modules, _) = read_modules(&pdir, &pjson.source_dirs)?;
    let app = Package {
        name: "app".to_owned(),
        direct_deps: vec![1],
        modules: vec![ModuleSource { name: "Main".to_owned(), bytes, in_source_dir: false }],
        ..Package::default()
    };
    let core = Package {
        name: "elm/core".to_owned(),
        direct_deps: Vec::new(),
        exposed: pjson.exposed,
        kernel_modules: kernel_modules(&pdir),
        modules,
    };
    Ok(Project { packages: vec![app, core], root: 0 })
}

/// The dependencies Elm requires of the project it builds (`Elm/Outline.hs` `read`, before the
/// source directories are checked): elm/core for a package other than elm/core and, directly,
/// for an application; elm/json, direct or indirect, for an application (it decodes flags and
/// ports). A dependency's own `elm.json` is not held to this.
fn required_dependencies(elm: &ElmJson) -> Result<(), LoadError> {
    let has = |deps: &[(String, String)], name: &str| deps.iter().any(|(n, _)| n == name);
    let missing = |name: &str, why: &str| {
        Err(LoadError(format!(
            "elm.json: MISSING DEPENDENCY: I need to see an \"{name}\" dependency in it. {why}"
        )))
    };
    const CORE: &str = "The default imports of `List` and `Maybe` do not work without it.";
    if elm.kind == "package" {
        if !has(&elm.dependencies, "elm/core") && elm.name.as_deref() != Some("elm/core") {
            return missing("elm/core", CORE);
        }
    } else if !has(&elm.dependencies, "elm/core") {
        return missing("elm/core", CORE);
    } else if !has(&elm.dependencies, "elm/json") && !has(&elm.indirect, "elm/json") {
        return missing("elm/json", "It helps me handle flags and ports.");
    }
    Ok(())
}

fn read_elm_json(dir: &Path) -> Result<ElmJson, LoadError> {
    let text = std::fs::read_to_string(dir.join("elm.json"))
        .map_err(|e| LoadError(format!("{}: {e}", dir.join("elm.json").display())))?;
    parse_elm_json(&text).map_err(|e| at_file(dir, e))
}

/// An `elm.json: …` error of the project at `dir`, naming the file by its path.
fn at_file(dir: &Path, e: LoadError) -> LoadError {
    match e.0.strip_prefix("elm.json") {
        Some(rest) => LoadError(format!("{}{rest}", dir.join("elm.json").display())),
        None => e,
    }
}

/// The modules under `source_dirs` of `dir`, and their paths relative to `dir`.
fn read_modules(
    dir: &Path,
    source_dirs: &[String],
) -> Result<(Vec<ModuleSource>, Vec<String>), LoadError> {
    let mut modules = Vec::new();
    let mut paths = Vec::new();
    for sd in source_dirs {
        let root = dir.join(sd);
        let mut files = Vec::new();
        walk(&root, &mut files).map_err(|e| LoadError(format!("{}: {e}", root.display())))?;
        for f in files {
            let rel = f.strip_prefix(&root).expect("under its source directory");
            if !is_module_path(rel) {
                continue;
            }
            let name = module_name(rel)
                .ok_or_else(|| LoadError(format!("{}: non-UTF-8 path", f.display())))?;
            let bytes =
                std::fs::read(&f).map_err(|e| LoadError(format!("{}: {e}", f.display())))?;
            let rel_path: Vec<&str> =
                rel.components().filter_map(|c| c.as_os_str().to_str()).collect();
            paths.push(format!("{sd}/{}", rel_path.join("/")));
            modules.push(ModuleSource { name, bytes, in_source_dir: true });
        }
    }
    Ok((modules, paths))
}

/// The kernel modules of the sources at `dir`: `Elm.Kernel.X` for each `src/Elm/Kernel/X.js`.
fn kernel_modules(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir.join("src/Elm/Kernel"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension().is_some_and(|x| x == "js"))
                .then(|| p.file_stem()?.to_str().map(|s| format!("Elm.Kernel.{s}")))
                .flatten()
        })
        .collect();
    out.sort();
    out
}

/// A package version, `major.minor.patch`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub u16, pub u16, pub u16);

impl Version {
    /// Parses `1.0.5`.
    pub fn parse(s: &str) -> Option<Version> {
        let mut it = s.trim().split('.').map(|p| p.parse::<u16>().ok());
        let v = Version(it.next()??, it.next()??, it.next()??);
        it.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A package constraint, `1.0.0 <= v < 2.0.0`.
fn admits(constraint: &str, v: Version) -> Option<bool> {
    let parts: Vec<&str> = constraint.split_whitespace().collect();
    let [lo, lo_op, "v", hi_op, hi] = parts[..] else { return None };
    let (lo, hi) = (Version::parse(lo)?, Version::parse(hi)?);
    let above = match lo_op {
        "<=" => lo <= v,
        "<" => lo < v,
        _ => return None,
    };
    let below = match hi_op {
        "<" => v < hi,
        "<=" => v <= hi,
        _ => return None,
    };
    Some(above && below)
}

/// For a package with no given solution: each dependency, transitively, at the newest version
/// under `root` that satisfies every constraint met so far. A later constraint that the chosen
/// version breaks is an error (no backtracking: the CLI's convenience; the harness passes the
/// corpus solution).
fn newest_solution(
    root: &Path,
    deps: &[(String, String)],
) -> Result<Vec<(String, Version)>, LoadError> {
    let mut chosen: std::collections::BTreeMap<String, Version> = Default::default();
    let mut work: Vec<(String, String)> = deps.to_vec();
    while let Some((name, constraint)) = work.pop() {
        if let Some(&v) = chosen.get(&name) {
            if admits(&constraint, v) != Some(true) {
                return Err(LoadError(format!("{name} {v} does not satisfy {constraint:?}")));
            }
            continue;
        }
        let mut versions: Vec<Version> = std::fs::read_dir(root.join(&name))
            .map_err(|e| {
                LoadError(format!("missing package {name} under {}: {e}", root.display()))
            })?
            .flatten()
            .filter_map(|e| Version::parse(e.file_name().to_str()?))
            .filter(|&v| admits(&constraint, v) == Some(true))
            .collect();
        versions.sort();
        let v = versions.pop().ok_or_else(|| {
            LoadError(format!(
                "no version of {name} under {} satisfies {constraint:?}",
                root.display()
            ))
        })?;
        chosen.insert(name.clone(), v);
        let pjson = read_elm_json(&root.join(&name).join(v.to_string()))?;
        work.extend(pjson.dependencies);
    }
    Ok(chosen.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_application_elm_json() {
        let e = parse_elm_json(r#"{"type":"application","source-directories":["src","lib"],"elm-version":"0.19.1",
            "dependencies":{"direct":{"elm/core":"1.0.5"},"indirect":{}},"test-dependencies":{"direct":{},"indirect":{}}}"#)
        .unwrap();
        assert_eq!(e.source_dirs, ["src", "lib"]);
        assert_eq!(e.dependencies, [("elm/core".to_owned(), "1.0.5".to_owned())]);
    }

    #[test]
    fn the_built_project_needs_elm_core_and_an_application_elm_json() {
        // `Elm/Outline.hs` `read`: OutlineNoAppCore, OutlineNoAppJson, OutlineNoPkgCore.
        let app = |direct: &str, indirect: &str| {
            parse_elm_json(&format!(
                r#"{{"type":"application","source-directories":["src"],"elm-version":"0.19.1",
                "dependencies":{{"direct":{{{direct}}},"indirect":{{{indirect}}}}},
                "test-dependencies":{{"direct":{{}},"indirect":{{}}}}}}"#
            ))
            .unwrap()
        };
        let (core, json) = (r#""elm/core":"1.0.5""#, r#""elm/json":"1.1.3""#);
        let err = |e: &ElmJson| required_dependencies(e).unwrap_err().0;
        assert!(required_dependencies(&app(&format!("{core},{json}"), "")).is_ok());
        assert!(required_dependencies(&app(core, json)).is_ok(), "an indirect elm/json is enough");
        assert!(err(&app(core, "")).contains("\"elm/json\""));
        assert!(err(&app(json, core)).contains("\"elm/core\""), "elm/core must be direct");
        let pkg = |name: &str, deps: &str| {
            parse_elm_json(&format!(
                r#"{{"type":"package","name":"{name}","dependencies":{{{deps}}}}}"#
            ))
            .unwrap()
        };
        assert!(required_dependencies(&pkg("a/b", r#""elm/core":"1.0.0 <= v < 2.0.0""#)).is_ok());
        assert!(err(&pkg("a/b", "")).contains("\"elm/core\""));
        assert!(required_dependencies(&pkg("elm/core", "")).is_ok(), "elm/core itself");
    }

    #[test]
    fn module_paths_are_upper_names() {
        assert!(
            is_module_path(Path::new("A.elm")) && is_module_path(Path::new("Html/Attributes.elm"))
        );
        assert!(is_module_path(Path::new("Élan/B.elm")), "Unicode 7 uppercase starts");
        assert!(!is_module_path(Path::new("cli/src/templates/add/advanced.elm")));
        assert!(!is_module_path(Path::new("A/b.elm")) && !is_module_path(Path::new("A-B.elm")));
        assert!(!is_module_path(Path::new("A.js")));
    }

    #[test]
    fn a_package_keeps_its_name() {
        let pkg =
            parse_elm_json(r#"{"type":"package","name":"elm/core","dependencies":{}}"#).unwrap();
        assert_eq!(pkg.name.as_deref(), Some("elm/core"));
        assert!(
            parse_elm_json(r#"{"type":"package","dependencies":{}}"#).is_err(),
            "a package needs a name"
        );
        let app = parse_elm_json(
            r#"{"type":"application","source-directories":["src"],"dependencies":{"direct":{}}}"#,
        )
        .unwrap();
        assert_eq!(app.name, None);
    }

    #[test]
    fn module_names_follow_paths() {
        assert_eq!(module_name(Path::new("A/B.elm")).as_deref(), Some("A.B"));
        assert_eq!(module_name(Path::new("Main.elm")).as_deref(), Some("Main"));
    }

    #[test]
    fn rejects_bad_json() {
        assert!(parse_elm_json("{ \"type\": ").is_err());
        assert!(parse_elm_json("{\"type\":\"widget\"}").is_err());
    }

    /// A scratch packages root with elm/core (two versions, one kernel module) and a package
    /// depending on it.
    fn scratch_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("nuni-load-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        for v in ["1.0.4", "1.0.5"] {
            put(
                &format!("elm/core/{v}/elm.json"),
                r#"{"type":"package","name":"elm/core","exposed-modules":{"Primitives":["Basics"],"Lists":["List"]},"dependencies":{}}"#,
            );
            put(
                &format!("elm/core/{v}/src/Basics.elm"),
                &format!("module Basics exposing (..)\n\n-- {v}\n\nx =\n    1\n"),
            );
            put(
                &format!("elm/core/{v}/src/List.elm"),
                "module List exposing (..)\n\n\ny =\n    1\n",
            );
            put(&format!("elm/core/{v}/src/Elm/Kernel/Basics.js"), "");
        }
        put(
            "me/util/1.0.0/elm.json",
            r#"{"type":"package","name":"me/util","exposed-modules":["Util"],"dependencies":{"elm/core":"1.0.0 <= v < 2.0.0"}}"#,
        );
        put("me/util/1.0.0/src/Util.elm", "module Util exposing (..)\n\n\nz =\n    1\n");
        put(
            "elm/json/1.1.3/elm.json",
            r#"{"type":"package","name":"elm/json","exposed-modules":["Json"],"dependencies":{"elm/core":"1.0.0 <= v < 2.0.0"}}"#,
        );
        put("elm/json/1.1.3/src/Json.elm", "module Json exposing (..)\n\n\nj =\n    1\n");
        root
    }

    #[test]
    fn an_application_loads_its_direct_and_indirect_dependencies() {
        let root = scratch_root("app");
        let app = root.join("app");
        std::fs::create_dir_all(app.join("src")).unwrap();
        std::fs::write(
            app.join("elm.json"),
            r#"{"type":"application","source-directories":["src"],"elm-version":"0.19.1",
               "dependencies":{"direct":{"elm/core":"1.0.4","me/util":"1.0.0"},"indirect":{"elm/json":"1.1.3"}}}"#,
        )
        .unwrap();
        std::fs::write(app.join("src/Main.elm"), "module Main exposing (..)\n\n\nm =\n    1\n")
            .unwrap();
        let (p, paths) = load_with(&app, &Packages { root: &root, solution: None }).unwrap();
        let names: Vec<&str> = p.packages.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["app", "elm/core", "elm/json", "me/util"]);
        assert_eq!(paths, ["src/Main.elm"]);
        // The application imports from its direct dependencies only (not elm/json).
        assert_eq!(p.packages[0].direct_deps, [1, 3]);
        let core = &p.packages[1];
        assert_eq!(core.exposed, ["Basics", "List"], "labelled groups are flattened in order");
        assert_eq!(core.kernel_modules, ["Elm.Kernel.Basics"]);
        assert_eq!(core.modules.len(), 2);
        assert_eq!(p.packages[3].direct_deps, [1]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_package_takes_the_newest_admitted_versions_or_the_given_solution() {
        let root = scratch_root("pkg");
        let dir = root.join("me/util/1.0.0");
        let (p, _) = load_with(&dir, &Packages { root: &root, solution: None }).unwrap();
        assert_eq!(p.packages.len(), 2);
        let basics =
            |p: &Project| String::from_utf8(p.packages[1].modules[0].bytes.clone()).unwrap();
        // The newest admitted elm/core is 1.0.5; a given solution can pin 1.0.4.
        assert!(basics(&p).contains("1.0.5"), "{}", basics(&p));
        let pinned = [("elm/core".to_owned(), "1.0.4".to_owned())];
        let (q, _) = load_with(&dir, &Packages { root: &root, solution: Some(&pinned) }).unwrap();
        assert!(basics(&q).contains("1.0.4"));
        // Missing packages are named.
        let bad = [("elm/core".to_owned(), "9.9.9".to_owned())];
        let err = load_with(&dir, &Packages { root: &root, solution: Some(&bad) }).unwrap_err();
        assert!(err.0.contains("elm/core 9.9.9"), "{err}");
        assert_eq!(admits("1.0.0 <= v < 2.0.0", Version(1, 0, 5)), Some(true));
        assert_eq!(admits("1.0.0 <= v < 2.0.0", Version(2, 0, 0)), Some(false));
        let _ = std::fs::remove_dir_all(&root);
    }
}
