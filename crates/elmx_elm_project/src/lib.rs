//! Parity scaffolding: reads an Elm project from disk into a [`elmx_driver::Project`].
//!
//! It reads `elm.json` (with a small std-only JSON reader), walks the `source-directories`
//! for `.elm` files, and names each module after its path (`src/A/B.elm` is `A.B`).
//! [`load_with`] also loads the dependencies, as sources, from a packages root laid out
//! `author/project/version/{elm.json,src}` (`$ELM_HOME/0.19.1/packages`, or the corpus source
//! cache). This crate is marked for removal once elmx has its own project format; no frontend
//! crate may depend on it.

pub mod core_library;
pub mod json;
pub mod test_library;

pub use test_library::add_tests;

use std::path::{Path, PathBuf};

use elmx_driver::{ModuleSource, Package, Project};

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
            .all(|c| c.as_os_str().to_str().is_some_and(elmx_syntax::unicode::is_upper_name))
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
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    load_with_threads(dir, pkgs, threads)
}

/// [`load_with`], reading the module files on at most `threads` threads (`elmx check
/// --jobs`). A read error is the first in walk order, whatever the thread count.
pub fn load_with_threads(
    dir: &Path,
    pkgs: &Packages<'_>,
    threads: usize,
) -> Result<(Project, Vec<String>), LoadError> {
    let elm = read_elm_json(dir)?;
    required_dependencies(&elm).map_err(|e| at_file(dir, e))?;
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
    // Two parallel passes: each package's elm.json and walk, then every file's read (the root
    // package holds most of the bytes, so one job per package would serialize on it).
    // Results and the first error come in package and walk order, whatever the thread count.
    let dirs: Vec<PathBuf> = std::iter::once(dir.to_path_buf())
        .chain(solution.iter().map(|(n, v)| pkgs.root.join(n).join(v.to_string())))
        .collect();
    // A thread costs about as much as walking a few packages or reading a few dozen files, so
    // each pass starts no more than its work pays for (small projects stay on one thread).
    let walkers = threads.min(1 + dirs.len() / PACKAGES_PER_THREAD);
    // elm/core is elmx's own, whatever version the project asks for.
    let is_core = |i: usize| i > 0 && solution[i - 1].0 == core_library::NAME;
    let loaded = parallel_in_order(walkers, dirs.len(), |i| -> Result<Option<Loaded>, LoadError> {
        if is_core(i) {
            return Ok(None);
        }
        let pdir = &dirs[i];
        if i > 0 && !pdir.is_dir() {
            return Ok(None);
        }
        let json = if i == 0 { None } else { Some(read_elm_json(pdir)?) };
        let source_dirs = json.as_ref().map_or(&elm.source_dirs, |j| &j.source_dirs);
        let Walked { modules, paths, files } = read_modules(pdir, source_dirs)?;
        Ok(Some(Loaded { json, modules, paths, files, kernel_modules: kernel_modules(pdir) }))
    });
    let mut loaded = loaded;
    let files: Vec<&PathBuf> =
        loaded.iter().flatten().flatten().flat_map(|l| l.files.iter()).collect();
    let readers = threads.min(1 + files.len() / FILES_PER_THREAD);
    let mut bytes = parallel_in_order(readers, files.len(), |i| {
        std::fs::read(files[i]).map_err(|e| LoadError(format!("{}: {e}", files[i].display())))
    })
    .into_iter();
    for l in loaded.iter_mut().flatten().flatten() {
        for m in &mut l.modules {
            m.bytes = bytes.next().expect("one read per file")?;
        }
    }
    let mut packages = Vec::with_capacity(dirs.len());
    let mut root_paths = Vec::new();
    let mut missing = Vec::new();
    for (i, l) in loaded.into_iter().enumerate() {
        let l = l?;
        if is_core(i) {
            packages.push(core_library::package());
            continue;
        }
        let Some(l) = l else {
            let (n, v) = &solution[i - 1];
            missing.push(format!("{n} {v}"));
            continue;
        };
        packages.push(match l.json {
            None => {
                root_paths = l.paths;
                Package {
                    direct_deps: deps_of(&elm.dependencies)?,
                    exposed: elm.exposed.clone(),
                    kernel_modules: l.kernel_modules,
                    modules: l.modules,
                    name: elm.name.clone().unwrap_or_else(|| "app".to_owned()),
                }
            }
            Some(pjson) => Package {
                name: solution[i - 1].0.clone(),
                direct_deps: deps_of(&pjson.dependencies)?,
                kernel_modules: l.kernel_modules,
                // What elmx has itself stands for a package's module of that name.
                modules: l
                    .modules
                    .into_iter()
                    .filter(|m| !(core_library::has(&m.name) && pjson.exposed.contains(&m.name)))
                    .collect(),
                exposed: pjson.exposed.into_iter().filter(|m| !core_library::has(m)).collect(),
            },
        });
    }
    if !missing.is_empty() {
        return Err(LoadError(format!(
            "missing packages under {}: {}",
            pkgs.root.display(),
            missing.join(", ")
        )));
    }
    Ok((Project { packages, root: 0 }, root_paths))
}

/// The modules a walk found: each without its bytes yet, with its path relative to the
/// project and its file.
struct Walked {
    modules: Vec<ModuleSource>,
    paths: Vec<String>,
    files: Vec<PathBuf>,
}

/// Packages walked, and files read, per loading thread at least (M6 CP4: below that a thread
/// costs more than it saves; noredink-ui, 36 packages and 323 files, still gets the threads).
const PACKAGES_PER_THREAD: usize = 4;
const FILES_PER_THREAD: usize = 16;

/// One package as a loading job returns it (`json` is `None` for the root).
struct Loaded {
    json: Option<ElmJson>,
    modules: Vec<ModuleSource>,
    paths: Vec<String>,
    files: Vec<PathBuf>,
    kernel_modules: Vec<String>,
}

/// `f` over `0..n` on at most `threads` threads, the results in index order.
fn parallel_in_order<R: Send>(threads: usize, n: usize, f: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let workers = threads.clamp(1, n.max(1));
    if workers == 1 {
        return (0..n).map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<Option<R>> = (0..n).map(|_| None).collect();
    let parts: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= n {
                            break mine;
                        }
                        mine.push((i, f(i)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    for (i, r) in parts.into_iter().flatten() {
        out[i] = Some(r);
    }
    out.into_iter().map(|r| r.expect("every index ran")).collect()
}

/// A standalone file as the one module of an application that depends on elmx's elm/core. The
/// driver names the module after its header.
pub fn load_file(bytes: Vec<u8>) -> Project {
    let app = Package {
        name: "app".to_owned(),
        direct_deps: vec![1],
        modules: vec![ModuleSource { name: "Main".to_owned(), bytes, in_source_dir: false }],
        ..Package::default()
    };
    Project { packages: vec![app, core_library::package()], root: 0 }
}

/// The project a program's file belongs to: the nearest directory above `file` with an
/// `elm.json`, if any, and the module `file` is in it (its path under a source directory).
pub fn project_of(file: &Path) -> Result<Option<(PathBuf, String)>, LoadError> {
    let at = |p: &Path, e: std::io::Error| LoadError(format!("{}: {e}", p.display()));
    let file = file.canonicalize().map_err(|e| at(file, e))?;
    let Some(dir) = file.ancestors().skip(1).find(|d| d.join("elm.json").is_file()) else {
        return Ok(None);
    };
    for source_dir in read_elm_json(dir)?.source_dirs {
        let source_dir = dir.join(source_dir);
        let source_dir = source_dir.canonicalize().map_err(|e| at(&source_dir, e))?;
        if let Some(name) = file.strip_prefix(&source_dir).ok().and_then(module_name) {
            return Ok(Some((dir.to_path_buf(), name)));
        }
    }
    Err(LoadError(format!(
        "{} is in no source directory of {}",
        file.display(),
        dir.join("elm.json").display()
    )))
}

/// The dependency Elm requires of the project it builds (`Elm/Outline.hs` `read`, before the
/// source directories are checked): elm/core for a package other than elm/core and, directly,
/// for an application. (Elm wants elm/json too, for flags and ports, which elmx does not have.)
/// A dependency's own `elm.json` is not held to this.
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
fn read_modules(dir: &Path, source_dirs: &[String]) -> Result<Walked, LoadError> {
    let mut modules = Vec::new();
    let mut paths = Vec::new();
    let mut found = Vec::new();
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
            let rel_path: Vec<&str> =
                rel.components().filter_map(|c| c.as_os_str().to_str()).collect();
            paths.push(format!("{sd}/{}", rel_path.join("/")));
            // Read later, in parallel (`load_with_threads`).
            modules.push(ModuleSource { name, bytes: Vec::new(), in_source_dir: true });
            found.push(f);
        }
    }
    Ok(Walked { modules, paths, files: found })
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
    fn the_built_project_needs_elm_core() {
        // `Elm/Outline.hs` `read`: OutlineNoAppCore, OutlineNoPkgCore.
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
        assert!(required_dependencies(&app(core, "")).is_ok(), "no elm/json: no flags or ports");
        assert!(required_dependencies(&app(core, json)).is_ok());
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
        let root = std::env::temp_dir().join(format!("elmx-load-{name}-{}", std::process::id()));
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
        let own = core_library::package();
        assert_eq!(core.exposed, own.exposed, "elm/core is elmx's own");
        assert_eq!(core.modules.len(), own.modules.len());
        assert_eq!(p.packages[2].exposed, ["Json"]);
        assert_eq!(p.packages[3].direct_deps, [1]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_package_takes_the_newest_admitted_versions_or_the_given_solution() {
        let root = scratch_root("pkg");
        let pkg = root.join("me/user");
        std::fs::create_dir_all(pkg.join("src")).unwrap();
        std::fs::write(
            pkg.join("elm.json"),
            r#"{"type":"package","name":"me/user","exposed-modules":[],
               "dependencies":{"elm/core":"1.0.0 <= v < 2.0.0","elm/json":"1.0.0 <= v < 2.0.0"}}"#,
        )
        .unwrap();
        let packages = Packages { root: &root, solution: None };
        let version = |s: &[(String, Version)], n: &str| {
            s.iter().find(|(name, _)| name == n).map(|&(_, v)| v)
        };
        let solved = solve(&pkg, &packages).unwrap();
        assert_eq!(version(&solved, "elm/json"), Some(Version(1, 1, 3)));
        assert_eq!(load_with(&pkg, &packages).unwrap().0.packages.len(), 3);
        // Missing packages are named; elm/core never is, being elmx's own.
        let bad = [
            ("elm/core".to_owned(), "9.9.9".to_owned()),
            ("elm/json".to_owned(), "9.9.9".to_owned()),
        ];
        let err = load_with(&pkg, &Packages { root: &root, solution: Some(&bad) }).unwrap_err();
        assert!(err.0.contains("elm/json 9.9.9") && !err.0.contains("elm/core"), "{err}");
        assert_eq!(admits("1.0.0 <= v < 2.0.0", Version(1, 0, 5)), Some(true));
        assert_eq!(admits("1.0.0 <= v < 2.0.0", Version(2, 0, 0)), Some(false));
        let _ = std::fs::remove_dir_all(&root);
    }
}
