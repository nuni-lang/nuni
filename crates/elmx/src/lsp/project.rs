use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use elmx_driver::{ModuleOutcome, ModuleSource, Options, Project, ProjectResult, Retain};
use elmx_elm_project::{self as elm, Packages, core_library, test_library};

use super::Document;
use crate::packages_root;

pub(super) fn root(file: &Path) -> Option<&Path> {
    if library(file).is_some() {
        return None;
    }
    file.ancestors().skip(1).find(|d| d.join("elm.json").is_file())
}

/// Where an editor finds the sources of a package that is built into the compiler.
fn library_dir(package: &str) -> Option<PathBuf> {
    let name = match package {
        core_library::NAME => "core/src",
        test_library::NAME => "test/src",
        _ => return None,
    };
    Some(elmx::toolchain::cache_dir()?.join(name))
}

/// The package built into the compiler that has the file `path`.
fn library(path: &Path) -> Option<&'static str> {
    [core_library::NAME, test_library::NAME]
        .into_iter()
        .find(|name| library_dir(name).is_some_and(|dir| path.starts_with(dir)))
}

fn source(name: &str) -> PathBuf {
    PathBuf::from(name.replace('.', "/")).with_extension("elm")
}

pub(super) fn dependency(path: &Path) -> bool {
    library(path).is_some() || packages_root().is_ok_and(|d| path.starts_with(d))
}

pub(super) struct Loaded {
    pub project: Project,
    files: BTreeMap<String, PathBuf>,
    dir: Option<PathBuf>,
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
                    .map(|m| (m.name.clone(), dir.join(source(&m.name))))
                    .collect();
                return Ok(Self {
                    project: Project { packages, root: 0 },
                    files,
                    dir: None,
                    threads,
                });
            }
            let bytes = match open.get(path) {
                Some(doc) => doc.text.as_bytes().to_vec(),
                None if path.is_file() => fs::read(path).map_err(|e| e.to_string())?,
                None => return Err("Missing source file".into()),
            };
            let project = elm::load_file(bytes);
            let files = BTreeMap::from([("Main".into(), path.to_owned())]);
            return Ok(Self { project, files, dir: None, threads });
        };
        let packages = packages_root()?;
        let pkgs = Packages { root: &packages, solution: None };
        let (mut project, mut paths) =
            elm::load_with_threads(dir, &pkgs, threads).map_err(|e| e.to_string())?;
        elm::add_tests(dir, &mut project, &mut paths).map_err(|e| e.to_string())?;
        let modules = &mut project.packages[project.root].modules;
        let mut files = BTreeMap::new();
        for (m, relative) in modules.iter_mut().zip(paths) {
            let file = dir.join(relative);
            if let Some(doc) = open.get(&file) {
                m.bytes = doc.text.as_bytes().to_vec();
            }
            files.insert(m.name.clone(), file);
        }
        for (file, doc) in open {
            if root(file) != Some(dir) || files.values().any(|p| p == file) {
                continue;
            }
            let json = fs::read_to_string(dir.join("elm.json")).map_err(|e| e.to_string())?;
            let manifest = elm::parse_elm_json(&json).map_err(|e| e.to_string())?;
            let tests = test_library::DIRS.map(str::to_owned);
            for sd in manifest.source_dirs.into_iter().chain(tests) {
                if let Ok(rel) = file.strip_prefix(dir.join(sd))
                    && elm::is_module_path(rel)
                    && let Some(name) = elm::module_name(rel)
                {
                    files.insert(name.clone(), file.clone());
                    modules.push(ModuleSource {
                        name,
                        bytes: doc.text.as_bytes().to_vec(),
                        in_source_dir: true,
                    });
                    break;
                }
            }
        }
        Ok(Self { project, files, dir: Some(dir.into()), threads })
    }

    pub fn check(&self, retain: Retain) -> ProjectResult {
        elmx_driver::check(
            &self.project,
            &Options { threads: self.threads, retain, ..Options::default() },
        )
    }

    pub fn module(&mut self, path: &Path) -> Option<&mut ModuleSource> {
        self.project.packages[self.project.root]
            .modules
            .iter_mut()
            .find(|m| self.files.get(&m.name).is_some_and(|p| p == path))
    }

    pub fn path(&self, m: &ModuleOutcome) -> Option<PathBuf> {
        if m.package == self.project.root {
            let files = &self.files;
            return files
                .get(&m.name)
                .or_else(|| files.values().next().filter(|_| files.len() == 1))
                .cloned();
        }
        let package = &self.project.packages[m.package].name;
        if let Some(dir) = library_dir(package) {
            return Some(dir.join(source(&m.name)));
        }
        let root = packages_root().ok()?;
        let solution =
            elm::solve(self.dir.as_ref()?, &Packages { root: &root, solution: None }).ok()?;
        let (_, v) = solution.iter().find(|(n, _)| n == package)?;
        Some(root.join(package).join(v.to_string()).join("src").join(source(&m.name)))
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
