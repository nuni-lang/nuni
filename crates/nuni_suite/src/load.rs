//! The test-project loader: a test directory or file as a [`Project`] on nuni's own library.
//!
//! A directory's modules are under its `src/`. It is an application, unless its `nuni.toml` names a
//! package of nuni's own, which may declare operators and use kernel values.

use std::path::{Path, PathBuf};

use nuni_driver::{ModuleSource, Package, Project};
use nuni_project::{core_library, manifest, module_name};

/// A file as the one module of an application, as `nuni run` builds it.
pub fn file(source: Vec<u8>) -> Project {
    nuni_project::load_file(source)
}

/// Every module under `dir`, a source directory, in path order, with its name.
fn modules_in(dir: &Path) -> Result<Vec<ModuleSource>, String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let (mut files, mut stack) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| at(&d, e))? {
            let p = e.map_err(|e| at(&d, e))?.path();
            if p.is_dir() { stack.push(p) } else { files.push(p) }
        }
    }
    files.sort();
    let module = |f: &PathBuf| {
        let name = module_name(f.strip_prefix(dir).expect("under its source directory"))?;
        let bytes = std::fs::read(f).map_err(|e| at(f, e));
        Some(bytes.map(|bytes| ModuleSource { name, bytes, in_source_dir: true }))
    };
    files.iter().filter_map(module).collect()
}

/// The package a test's `nuni.toml` names: `name = "nuni/…"`, which no project may take.
fn package_name(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(manifest::FILE)).ok()?;
    let name = text.lines().find_map(|l| l.strip_prefix("name = "))?;
    Some(name.trim_matches('"').to_owned())
}

/// Loads the test project at `dir`.
pub fn load(dir: &Path) -> Result<Project, String> {
    let mut root = Package {
        name: package_name(dir).unwrap_or_else(|| "app".to_owned()),
        direct_deps: vec![1],
        modules: modules_in(&dir.join(nuni_project::SOURCES))?,
        ..Package::default()
    };
    root.kernel_modules = core_library::kernel_modules(&root.modules);
    Ok(Project { packages: vec![root, core_library::package()], root: 0 })
}

/// A single-file test: `Main` of an application.
pub fn load_file(bytes: Vec<u8>) -> Project {
    let mut project = nuni_project::load_file(bytes);
    project.packages[project.root].modules[0].in_source_dir = true;
    project
}
