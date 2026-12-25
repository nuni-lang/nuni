//! The test-project loader (architecture: Conformance tests, "Loader"): a test directory or
//! file as a [`Project`], against the vendored prelude only (no dependency solving, no
//! `ELM_HOME`).
//!
//! The prelude is laid out `author/project/version/{elm.json,src}`. A test's dependencies must
//! be prelude packages at the prelude's version (a package's ranges admitting it); anything
//! else is a load error. Packages come in the order Elm's loader gives them: the root first,
//! then every package of the closure in name order.

use std::path::{Path, PathBuf};

use nuni_driver::{ModuleSource, Package, Project};

use crate::json::{self, Value};

/// A file as the one module of an application on nuni's own elm/core, as `nuni run` builds it.
pub fn file(source: Vec<u8>) -> Project {
    nuni_project::load_file(source)
}

/// An `elm.json`, as far as the loader reads it.
struct ElmJson {
    package: bool,
    name: Option<String>,
    source_dirs: Vec<String>,
    exposed: Vec<String>,
    /// Direct dependencies (an application's `direct`), with their version or range.
    dependencies: Vec<(String, String)>,
    /// An application's `indirect` dependencies.
    indirect: Vec<(String, String)>,
}

fn read_elm_json(dir: &Path) -> Result<ElmJson, String> {
    let file = dir.join("elm.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let at = |e: &str| format!("{}: {e}", file.display());
    let v = json::parse(&text).map_err(|e| at(&e))?;
    let package = match v.get("type").and_then(Value::as_str) {
        Some("package") => true,
        Some("application") => false,
        _ => return Err(at("\"type\" must be \"application\" or \"package\"")),
    };
    let strings = |v: Option<&Value>| -> Vec<String> {
        v.and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect())
            .unwrap_or_default()
    };
    let pairs = |o: Option<&Value>| -> Vec<(String, String)> {
        o.and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                    .collect()
            })
            .unwrap_or_default()
    };
    let deps = v.get("dependencies");
    let (dependencies, indirect) = if package {
        (pairs(deps), Vec::new())
    } else {
        (pairs(deps.and_then(|d| d.get("direct"))), pairs(deps.and_then(|d| d.get("indirect"))))
    };
    // `exposed-modules` is a list, or an object of labelled lists.
    let exposed = match v.get("exposed-modules") {
        Some(Value::Object(groups)) => groups.iter().flat_map(|(_, l)| strings(Some(l))).collect(),
        e => strings(e),
    };
    Ok(ElmJson {
        package,
        name: v.get("name").and_then(Value::as_str).map(str::to_owned),
        source_dirs: if package {
            vec!["src".into()]
        } else {
            strings(v.get("source-directories"))
        },
        exposed,
        dependencies,
        indirect,
    })
}

/// Whether `constraint` (an exact version, or Elm's `a.b.c <= v < x.y.z`) admits `version`.
fn admits(constraint: &str, version: &str) -> bool {
    let parse = |s: &str| -> Option<[u32; 3]> {
        let mut it = s.trim().split('.').map(|p| p.parse().ok());
        let v = [it.next()??, it.next()??, it.next()??];
        it.next().is_none().then_some(v)
    };
    let Some(v) = parse(version) else { return false };
    match constraint.split_once("<= v <") {
        Some((lo, hi)) => parse(lo).is_some_and(|lo| lo <= v) && parse(hi).is_some_and(|hi| v < hi),
        None => parse(constraint) == Some(v),
    }
}

/// The prelude's one version of package `name`.
fn prelude_version(prelude: &Path, name: &str) -> Result<String, String> {
    let dir = prelude.join(name);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|_| format!("{name} is not a prelude package"))?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    match versions.len() {
        1 => Ok(versions.remove(0)),
        _ => Err(format!("{}: the prelude holds one version of each package", dir.display())),
    }
}

/// Every `.nuni` file under `dir`, sorted by path component, skipping `elm-stuff`.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if e.file_type()?.is_dir() {
            if p.file_name().is_some_and(|n| n != "elm-stuff") {
                walk(&p, out)?;
            }
        } else if p.extension().is_some_and(|x| x == "nuni") {
            out.push(p);
        }
    }
    Ok(())
}

/// The modules under the source directories of `dir`, with their files: every file whose
/// path components are upper names (`A/B.nuni` is `A.B`); other `.nuni` files are not part of
/// the project.
fn module_paths(dir: &Path, source_dirs: &[String]) -> Result<Vec<(String, PathBuf)>, String> {
    let mut modules = Vec::new();
    for sd in source_dirs {
        let root = dir.join(sd);
        let mut files = Vec::new();
        walk(&root, &mut files).map_err(|e| format!("{}: {e}", root.display()))?;
        for f in files {
            let rel = f.strip_prefix(&root).expect("under its source directory").with_extension("");
            let parts: Option<Vec<&str>> =
                rel.components().map(|c| c.as_os_str().to_str()).collect();
            let Some(parts) = parts else { continue };
            if !parts.iter().all(|p| nuni_syntax::unicode::is_upper_name(p)) {
                continue;
            }
            modules.push((parts.join("."), f));
        }
    }
    Ok(modules)
}

fn read_modules(dir: &Path, source_dirs: &[String]) -> Result<Vec<ModuleSource>, String> {
    module_paths(dir, source_dirs)?
        .into_iter()
        .map(|(name, f)| {
            let bytes = std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            Ok(ModuleSource { name, bytes, in_source_dir: true })
        })
        .collect()
}

/// A test's root modules and their files, in the order [`load`] gives them.
pub fn module_files(case: &crate::header::TestCase) -> Result<Vec<(String, PathBuf)>, String> {
    match case {
        crate::header::TestCase::File(f) => Ok(vec![("Main".to_owned(), f.clone())]),
        crate::header::TestCase::Dir(d) => module_paths(d, &read_elm_json(d)?.source_dirs),
    }
}

/// `Elm.Kernel.X` for each `src/Elm/Kernel/X.js` of `dir`, sorted.
fn kernel_modules(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir.join("src/Elm/Kernel"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "js") {
                p.file_stem()?.to_str().map(|s| format!("Elm.Kernel.{s}"))
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out
}

/// Loads the test project at `dir` against `prelude`.
pub fn load(dir: &Path, prelude: &Path) -> Result<Project, String> {
    let elm = read_elm_json(dir)?;
    let modules = read_modules(dir, &elm.source_dirs)?;
    let root = Package {
        name: elm.name.clone().filter(|_| elm.package).unwrap_or_else(|| "app".to_owned()),
        direct_deps: Vec::new(),
        exposed: if elm.package { elm.exposed.clone() } else { Vec::new() },
        kernel_modules: kernel_modules(dir),
        modules,
        ..Package::default()
    };
    with_dependencies(root, &elm, prelude)
}

/// A single-file test: `Main` of a one-module application with
/// [`crate::header::TEST_ELM_JSON`]'s dependencies.
pub fn load_file(bytes: Vec<u8>, prelude: &Path) -> Result<Project, String> {
    let root = Package {
        name: "app".to_owned(),
        modules: vec![ModuleSource { name: "Main".to_owned(), bytes, in_source_dir: true }],
        ..Package::default()
    };
    let elm = ElmJson {
        package: false,
        name: None,
        source_dirs: Vec::new(),
        exposed: Vec::new(),
        dependencies: vec![
            ("elm/core".into(), "1.0.5".into()),
            ("elm/json".into(), "1.1.3".into()),
        ],
        indirect: Vec::new(),
    };
    with_dependencies(root, &elm, prelude)
}

/// `root` and the prelude packages its `elm.json` closes over, in name order, with every
/// package's direct dependencies as indices.
fn with_dependencies(mut root: Package, elm: &ElmJson, prelude: &Path) -> Result<Project, String> {
    // The closure: an application lists every package it uses; a package's ranges pull in
    // their own dependencies.
    let mut found: Vec<(String, String, ElmJson)> = Vec::new();
    let mut todo: Vec<(String, String)> =
        elm.dependencies.iter().chain(&elm.indirect).cloned().collect();
    while let Some((name, constraint)) = todo.pop() {
        let version = prelude_version(prelude, &name)?;
        if !admits(&constraint, &version) {
            return Err(format!("{name} {constraint}: the prelude has {version}"));
        }
        if found.iter().any(|(n, _, _)| *n == name) {
            continue;
        }
        let pj = read_elm_json(&prelude.join(&name).join(&version))?;
        todo.extend(pj.dependencies.iter().cloned());
        found.push((name, version, pj));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let index = |n: &str| found.iter().position(|(m, _, _)| m == n).map(|i| i + 1);
    let deps_of = |deps: &[(String, String)]| -> Vec<usize> {
        deps.iter().filter_map(|(n, _)| index(n)).collect()
    };
    root.direct_deps = deps_of(&elm.dependencies);
    let mut packages = vec![root];
    for (name, version, pj) in &found {
        let dir = prelude.join(name).join(version);
        packages.push(Package {
            name: name.clone(),
            direct_deps: deps_of(&pj.dependencies),
            exposed: pj.exposed.clone(),
            kernel_modules: kernel_modules(&dir),
            modules: read_modules(&dir, &pj.source_dirs)?,
            ..Package::default()
        });
    }
    Ok(Project { packages, root: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dependency_outside_the_prelude_does_not_load() {
        let prelude = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/suite-load-test");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let app = |deps: &str| {
            std::fs::write(
                dir.join("elm.json"),
                format!(r#"{{"type": "application", "source-directories": ["src"], "dependencies": {{"direct": {{{deps}}}, "indirect": {{}}}}}}"#),
            )
            .unwrap();
            load(&dir, &prelude)
        };
        assert!(app(r#""elm/core": "1.0.5", "elm/json": "1.1.3""#).is_ok());
        let e = app(r#""elm/core": "1.0.5", "elm/html": "1.0.0""#).unwrap_err();
        assert!(e.contains("elm/html is not a prelude package"), "{e}");
        let e = app(r#""elm/core": "1.0.4""#).unwrap_err();
        assert!(e.contains("the prelude has 1.0.5"), "{e}");
    }

    #[test]
    fn constraints_admit_versions() {
        assert!(admits("1.0.5", "1.0.5"));
        assert!(!admits("1.0.4", "1.0.5"));
        assert!(admits("1.0.0 <= v < 2.0.0", "1.0.5"));
        assert!(!admits("1.0.0 <= v < 1.0.5", "1.0.5"));
        assert!(!admits("1.0", "1.0.5"));
    }
}
