use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use nuni_driver::{ModuleOutcome, ModuleSource, Options, Origin, Project, ProjectResult, Retain};
use nuni_project::git::Store;
use nuni_project::{self as projects, core_library, manifest, test_library};

use super::Document;

pub(super) fn root(file: &Path) -> Option<&Path> {
    if library(file).is_some() {
        return None;
    }
    file.ancestors().skip(1).find(|d| d.join(manifest::FILE).is_file())
}

/// Where an editor finds the sources of a package that is built into the compiler.
fn library_dir(package: &str) -> Option<PathBuf> {
    let name = match package {
        core_library::NAME => "core/src",
        test_library::NAME => "test/src",
        _ => return None,
    };
    Some(nuni::toolchain::cache_dir()?.join(name))
}

/// The package built into the compiler that has the file `path`.
fn library(path: &Path) -> Option<&'static str> {
    [core_library::NAME, test_library::NAME]
        .into_iter()
        .find(|name| library_dir(name).is_some_and(|dir| path.starts_with(dir)))
}

fn source(name: &str) -> PathBuf {
    PathBuf::from(name.replace('.', "/")).with_extension("nuni")
}

pub(super) fn dependency(path: &Path) -> bool {
    library(path).is_some() || crate::store().is_ok_and(|s| path.starts_with(s.root))
}

pub(super) struct Loaded {
    pub project: Project,
    /// By package and module; none for a package that is part of the compiler.
    files: BTreeMap<(usize, String), PathBuf>,
    threads: usize,
}

impl Loaded {
    pub fn load(path: &Path, open: &BTreeMap<PathBuf, Document>) -> Result<Self, String> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(3));
        let Some(dir) = root(path) else {
            if let Some((name, dir)) =
                library(path).and_then(|name| Some((name, library_dir(name)?)))
            {
                let mut packages = vec![core_library::package()];
                if name == test_library::NAME {
                    packages.insert(0, test_library::package(Some(1)));
                }
                let files = packages[0]
                    .modules
                    .iter()
                    .map(|m| ((0, m.name.clone()), dir.join(source(&m.name))))
                    .collect();
                return Ok(Self { project: Project { packages, root: 0 }, files, threads });
            }
            let bytes = match open.get(path) {
                Some(doc) => doc.text.as_bytes().to_vec(),
                None if path.is_file() => fs::read(path).map_err(|e| e.to_string())?,
                None => return Err("Missing source file".into()),
            };
            let project = projects::load_file(bytes);
            let files = BTreeMap::from([((0, "Main".into()), path.to_owned())]);
            return Ok(Self { project, files, threads });
        };
        // What is not here yet is for a command to fetch, not for a letter typed.
        let store = Store { online: false, ..crate::store()? };
        let projects::Loaded { mut project, files: found } =
            projects::load(dir, &store, threads, true).map_err(|e| e.to_string())?;
        let mut files = BTreeMap::new();
        for (i, (package, found)) in project.packages.iter_mut().zip(found).enumerate() {
            for (m, file) in package.modules.iter_mut().zip(found) {
                if let Some(doc) = open.get(&file) {
                    m.bytes = doc.text.as_bytes().to_vec();
                }
                files.insert((i, m.name.clone()), file);
            }
        }
        let own = project.root;
        for (file, doc) in open {
            if root(file) != Some(dir) || files.values().any(|p| p == file) {
                continue;
            }
            for place in std::iter::once(projects::SOURCES).chain(test_library::DIRS) {
                if let Ok(rel) = file.strip_prefix(dir.join(place))
                    && projects::is_module_path(rel)
                    && let Some(name) = projects::module_name(rel)
                {
                    files.insert((own, name.clone()), file.clone());
                    if place != projects::SOURCES {
                        project.packages[own].test_modules.push(name.clone());
                    }
                    project.packages[own].modules.push(ModuleSource {
                        name,
                        bytes: doc.text.as_bytes().to_vec(),
                        in_source_dir: true,
                    });
                    break;
                }
            }
        }
        Ok(Self { project, files, threads })
    }

    /// Whether the module's errors are the reader's to mend.
    pub fn own(&self, m: &ModuleOutcome) -> bool {
        m.package == self.project.root || self.project.packages[m.package].origin == Origin::Path
    }

    pub fn check(&self, retain: Retain) -> ProjectResult {
        nuni_driver::check(
            &self.project,
            &Options { threads: self.threads, retain, ..Options::default() },
        )
    }

    pub fn module(&mut self, path: &Path) -> Option<&mut ModuleSource> {
        let root = self.project.root;
        self.project.packages[root]
            .modules
            .iter_mut()
            .find(|m| self.files.get(&(root, m.name.clone())).is_some_and(|p| p == path))
    }

    pub fn path(&self, m: &ModuleOutcome) -> Option<PathBuf> {
        if let Some(file) = self.files.get(&(m.package, m.name.clone())) {
            return Some(file.clone());
        }
        if m.package == self.project.root {
            // A file on its own is named by its header.
            return self.files.values().next().filter(|_| self.files.len() == 1).cloned();
        }
        Some(library_dir(&self.project.packages[m.package].name)?.join(source(&m.name)))
    }

    pub fn location(&self, m: &ModuleOutcome) -> Option<PathBuf> {
        let path = self.path(m)?;
        if library(&path).is_some() {
            materialize(&path, m.source.bytes()).ok()?;
        }
        Some(path)
    }
}

fn materialize(path: &Path, src: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|bytes| bytes == src)
        && fs::metadata(path)?.permissions().readonly()
    {
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let mut permissions = file.metadata()?.permissions();
    permissions.set_readonly(true);
    file.set_permissions(permissions)?;
    file.write_all(src)?;
    fs::rename(tmp, path)
}
