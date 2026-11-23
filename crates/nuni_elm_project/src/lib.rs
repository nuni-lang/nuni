//! Parity scaffolding: reads an Elm project from disk into a [`nuni_driver::Project`].
//!
//! It reads `elm.json` (with a small std-only JSON reader), walks the `source-directories`
//! for `.elm` files, and names each module after its path (`src/A/B.elm` is `A.B`). Package
//! dependencies are read but not loaded in milestone 1. This crate is marked for removal once
//! nuni has its own project format; no frontend crate may depend on it.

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
    let dependencies = direct
        .and_then(json::Value::as_object)
        .map(|o| {
            o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned()))).collect()
        })
        .unwrap_or_default();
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
    Ok(ElmJson { kind, source_dirs, dependencies, name })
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

/// Loads the project rooted at `dir` (the directory holding `elm.json`).
pub fn load(dir: &Path) -> Result<Project, LoadError> {
    load_with_paths(dir).map(|(project, _)| project)
}

/// Like [`load`], and also returns each root module's path relative to `dir`
/// (`src/A/B.elm`, with `/` separators), in the order of the root package's modules.
pub fn load_with_paths(dir: &Path) -> Result<(Project, Vec<String>), LoadError> {
    let text = std::fs::read_to_string(dir.join("elm.json"))
        .map_err(|e| LoadError(format!("{}: {e}", dir.join("elm.json").display())))?;
    let elm = parse_elm_json(&text)?;
    let mut modules = Vec::new();
    let mut paths = Vec::new();
    for sd in &elm.source_dirs {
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
    // A package keeps its `author/project` name (it decides `ParseOptions`); an application's
    // name has no `/`.
    let name = elm.name.clone().unwrap_or_else(|| "app".to_owned());
    let project =
        Project { packages: vec![Package { name, modules, ..Package::default() }], root: 0 };
    Ok((project, paths))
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
}
