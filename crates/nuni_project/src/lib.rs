//! Projects on disk: `nuni.toml` ([`manifest`]), the packages it asks for ([`resolve`], [`git`],
//! [`lock`]), and all their modules as an [`nuni_driver::Project`]. A module is named after its
//! path: `src/A/B.nuni` is `A.B`.

pub mod core_library;
pub mod git;
mod hash;
pub mod json;
pub mod lock;
pub mod manifest;
pub mod resolve;
pub mod test_library;
mod toml;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nuni_driver::{ModuleSource, Origin, Package, Project, Rename};

pub use manifest::{Manifest, Version};
use resolve::Found;

/// Why a project could not be loaded.
#[derive(Debug)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

/// Where the sources of every project are, and those of its tests and benchmarks.
pub const SOURCES: &str = "src";

/// The project in the directory it is in, and where its files are.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The modules, those of the root package first.
    pub project: Project,
    /// Per package, the file of each of its modules; none for one that is part of the compiler.
    pub files: Vec<Vec<PathBuf>>,
}

/// Loads the project in `dir`, with its tests and benchmarks and what they use if `tests`, on at
/// most `threads` threads. Files are named by way of `dir`.
pub fn load(
    dir: &Path,
    store: &git::Store,
    threads: usize,
    tests: bool,
) -> Result<Loaded, LoadError> {
    let project = Manifest::read(dir)?;
    let resolved = resolve::locked(dir, &project, store)?;
    let core = project.name == core_library::NAME;
    // The root, elm/core, the packages, and what tests are written with.
    let kept: Vec<usize> =
        (0..resolved.packages.len()).filter(|&i| tests || !resolved.packages[i].dev).collect();
    let first = if core { 1 } else { 2 };
    let at = |i: usize| kept.iter().position(|&k| k == i).map(|n| n + first);
    let mut files = vec![modules_in(&dir.join(SOURCES))?];
    let sources = files[0].len();
    if tests {
        for sub in test_library::DIRS.map(|d| dir.join(d)) {
            if sub.is_dir() {
                files[0].extend(modules_in(&sub)?);
            }
        }
    }
    let mut seen = BTreeMap::new();
    for (name, file) in &files[0] {
        if let Some(other) = seen.insert(name, file) {
            return Err(LoadError(format!(
                "{} and {} are both the module {name}: one needs another name",
                other.display(),
                file.display()
            )));
        }
    }
    let own: Vec<_> =
        if tests { project.all().collect() } else { project.dependencies.iter().collect() };
    let mut root = package(&project, own.iter().zip(&resolved.direct).map(|(d, &i)| (*d, at(i))));
    root.test_modules = files[0][sources..].iter().map(|(name, _)| name.clone()).collect();
    let dev = resolved.direct[project.dependencies.len()..].iter();
    root.test_deps = dev.filter_map(|&i| at(i)).collect();
    let mut packages = Vec::new();
    if core {
        root.kernel_modules = core_library::package().kernel_modules;
    } else {
        root.direct_deps.push(1);
        packages.push(core_library::package());
        files.push(Vec::new());
    }
    for &i in &kept {
        let Found { dir, manifest, locked, deps, .. } = &resolved.packages[i];
        let deps = manifest.dependencies.iter().zip(deps).map(|(d, &i)| (d, at(i)));
        let mut p = package(manifest, deps);
        p.direct_deps.push(1);
        p.origin = if locked.is_some() { Origin::Fetched } else { Origin::Path };
        files.push(modules_in(&dir.join(SOURCES))?);
        packages.push(p);
    }
    if tests && project.name != test_library::NAME {
        root.direct_deps.push(packages.len() + 1);
        root.test_deps.push(packages.len() + 1);
        packages.push(test_library::package((!core).then_some(1)));
        files.push(Vec::new());
    } else if project.name == test_library::NAME {
        root.kernel_modules = test_library::package(None).kernel_modules;
    }
    packages.insert(0, root);
    let all: Vec<(usize, String, PathBuf)> = files
        .iter_mut()
        .enumerate()
        .flat_map(|(p, files)| std::mem::take(files).into_iter().map(move |(n, f)| (p, n, f)))
        .collect();
    let readers = threads.min(1 + all.len() / FILES_PER_THREAD);
    let bytes = parallel_in_order(readers, all.len(), |i| {
        std::fs::read(&all[i].2).map_err(|e| LoadError(format!("{}: {e}", all[i].2.display())))
    });
    let mut paths: Vec<Vec<PathBuf>> = vec![Vec::new(); packages.len()];
    for ((p, name, file), bytes) in all.into_iter().zip(bytes) {
        packages[p].modules.push(ModuleSource { name, bytes: bytes?, in_source_dir: true });
        paths[p].push(file);
    }
    let project = Project { packages, root: 0 };
    agree(&project, dir)?;
    Ok(Loaded { project, files: paths })
}

/// The package of `manifest`, with those of its dependencies that are there, by index.
fn package<'a>(
    manifest: &Manifest,
    deps: impl Iterator<Item = (&'a manifest::Dependency, Option<usize>)>,
) -> Package {
    let mut p = Package {
        name: manifest.name.clone(),
        exposed: manifest.exposed.clone(),
        ..Package::default()
    };
    for (d, package) in deps.filter_map(|(d, i)| Some((d, i?))) {
        p.direct_deps.push(package);
        p.renames.extend(d.modules.iter().map(|(theirs, ours)| Rename {
            package,
            theirs: theirs.clone(),
            ours: ours.clone(),
        }));
    }
    p
}

/// That each package has the modules it says, and no two of the same name to import.
fn agree(project: &Project, dir: &Path) -> Result<(), LoadError> {
    for (i, p) in project.packages.iter().enumerate() {
        if i != project.root && p.origin == Origin::Library {
            continue;
        }
        let error = |e: String| match i == project.root {
            true => Err(manifest::at_file(dir, &e)),
            false => Err(LoadError(format!("{}: {e}", p.name))),
        };
        if let Some(name) = p.exposed.iter().find(|e| !p.modules.iter().any(|m| m.name == **e)) {
            return error(format!("it exposes {name}, and there is no such module in src/"));
        }
        for r in &p.renames {
            let dependency = &project.packages[r.package];
            if !dependency.exposed.contains(&r.theirs) {
                return error(format!(
                    "{} exposes no {}, which is to be called {}",
                    dependency.name, r.theirs, r.ours
                ));
            }
        }
        // By the name it is imported as: who has it, and what it is called there.
        let mut seen: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        for &d in &p.direct_deps {
            let dependency = &project.packages[d];
            for theirs in &dependency.exposed {
                let ours = p.name_of(d, theirs);
                let Some((other, _)) = seen.insert(ours, (&dependency.name, theirs)) else {
                    continue;
                };
                // elm/core, which cannot be asked to change, comes after the others.
                let (renamed, their) = match dependency.origin {
                    Origin::Library => (other, seen_name(p, project, other, ours)),
                    _ => (dependency.name.as_str(), theirs.as_str()),
                };
                return error(format!(
                    "both {other} and {} have a module {ours}. Another name for one of them, for this project alone:\n\n    \"{renamed}\" = {{ …, modules = {{ {their} = \"Other{}\" }} }}\n",
                    dependency.name,
                    their.replace('.', "")
                ));
            }
        }
        // One that core has too stays with the driver, which says so where it is imported.
        let local = p.modules.iter().find_map(|m| {
            let (package, theirs) = seen.get(m.name.as_str())?;
            let library = [core_library::NAME, test_library::NAME].contains(package);
            (!library).then_some((m, package, theirs))
        });
        if let Some((m, package, theirs)) = local {
            return error(format!(
                "{package} has a module {} as this project does. Another name for it here:\n\n    \"{package}\" = {{ …, modules = {{ {theirs} = \"Other{}\" }} }}\n",
                m.name,
                m.name.replace('.', "")
            ));
        }
    }
    Ok(())
}

/// What the dependency `package` of `p` calls the module that is `ours` to `p`.
fn seen_name<'a>(p: &'a Package, project: &Project, package: &str, ours: &'a str) -> &'a str {
    let rename =
        p.renames.iter().find(|r| r.ours == ours && project.packages[r.package].name == package);
    rename.map_or(ours, |r| &r.theirs)
}

/// The directories of the packages that the project in `dir` has in directories, and of those that
/// these have, as far as they can be read.
pub fn neighbours(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(dir) = todo.pop() {
        let Ok(manifest) = Manifest::read(&dir) else { continue };
        for d in manifest.all() {
            if let manifest::Source::Path(path) = &d.source
                && let Ok(place) = dir.join(path).canonicalize()
                && !found.contains(&place)
            {
                found.push(place.clone());
                todo.push(place);
            }
        }
    }
    found
}

pub(crate) fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        // A link to a directory is not followed: it could lead round.
        if e.file_type()?.is_dir() {
            if !e.file_name().as_encoded_bytes().starts_with(b".") {
                walk(&p, out)?;
            }
        } else if p.extension().is_some_and(|x| x == "nuni") {
            out.push(p);
        }
    }
    Ok(())
}

/// The modules under `root` and their files.
fn modules_in(root: &Path) -> Result<Vec<(String, PathBuf)>, LoadError> {
    let mut files = Vec::new();
    walk(root, &mut files).map_err(|e| LoadError(format!("{}: {e}", root.display())))?;
    let mut modules = Vec::new();
    for f in files {
        let rel = f.strip_prefix(root).expect("under its source directory");
        if !is_module_path(rel) {
            continue;
        }
        let name = module_name(rel);
        let name = name.ok_or_else(|| LoadError(format!("{}: non-UTF-8 path", f.display())))?;
        modules.push((name, f));
    }
    Ok(modules)
}

/// The module name a path implies, relative to its source directory: `A/B.nuni` is `A.B`.
pub fn module_name(rel: &Path) -> Option<String> {
    let stem = rel.with_extension("");
    let parts: Option<Vec<&str>> = stem.components().map(|c| c.as_os_str().to_str()).collect();
    Some(parts?.join("."))
}

/// Whether every component of `rel` (a path under a source directory) is an upper name, so
/// the file is a module Elm can build (`A/B.nuni`); other `.nuni` files (templates, scripts) are
/// not part of the project.
pub fn is_module_path(rel: &Path) -> bool {
    let stem = rel.with_extension("");
    rel.extension().is_some_and(|e| e == "nuni")
        && stem
            .components()
            .all(|c| c.as_os_str().to_str().is_some_and(nuni_syntax::unicode::is_upper_name))
}

/// Files read per loading thread at least: below that a thread costs more than it saves.
const FILES_PER_THREAD: usize = 16;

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

/// A standalone file as the one module of an application that depends on nuni's elm/core. The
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

/// The nearest directory above `file` with a project, if any, and the module `file` is in it.
pub fn project_of(file: &Path) -> Result<Option<(PathBuf, String)>, LoadError> {
    let file = file.canonicalize().map_err(|e| LoadError(format!("{}: {e}", file.display())))?;
    let Some(dir) = file.ancestors().skip(1).find(|d| d.join(manifest::FILE).is_file()) else {
        return Ok(None);
    };
    let sources = dir.join(SOURCES);
    let sources = sources.canonicalize().unwrap_or(sources);
    match file.strip_prefix(&sources).ok().and_then(module_name) {
        Some(name) => Ok(Some((dir.to_path_buf(), name))),
        None => Err(LoadError(format!("{} is not in {}", file.display(), sources.display()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_paths_are_upper_names() {
        assert!(
            is_module_path(Path::new("A.nuni")) && is_module_path(Path::new("Html/Attributes.nuni"))
        );
        assert!(is_module_path(Path::new("Élan/B.nuni")), "Unicode 7 uppercase starts");
        assert!(!is_module_path(Path::new("cli/src/templates/add/advanced.nuni")));
        assert!(!is_module_path(Path::new("A/b.nuni")) && !is_module_path(Path::new("A-B.nuni")));
        assert!(!is_module_path(Path::new("A.js")));
    }
}
