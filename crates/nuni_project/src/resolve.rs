//! Which packages a project needs, and which state of each.
//!
//! A program has one version of a package: the highest that anything in it asks for. A package
//! states the least version it works with, and any later one that is like it does
//! too; so there is nothing to search (R. Cox, "Minimal Version Selection", 2018). What the project
//! itself takes from a directory or at a commit stands for that package everywhere.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::git::{self, Store};
use crate::lock::{self, Lock, Locked};
use crate::manifest::{Dependency, Manifest, Source, Wanted};
use crate::{LoadError, Version};

/// A package that a project needs.
#[derive(Clone, Debug)]
pub struct Found {
    /// `owner/name`.
    pub name: String,
    /// Where it is on this machine.
    pub dir: PathBuf,
    /// What it says of itself.
    pub manifest: Manifest,
    /// Its state, for one from a repository.
    pub locked: Option<Locked>,
    /// What it uses, as indices of the others.
    pub deps: Vec<usize>,
    /// Whether only the project's tests need it.
    pub dev: bool,
}

/// Every package the project needs, in the order they are met; and what it uses itself, its
/// tests' packages last.
#[derive(Clone, Debug)]
pub struct Resolved {
    /// The packages.
    pub packages: Vec<Found>,
    /// The project's own dependencies: indices, in the order of [`Manifest::all`].
    pub direct: Vec<usize>,
}

/// The state of a package.
struct State {
    dir: PathBuf,
    locked: Option<Locked>,
}

/// One that asks for a package, and what for.
struct Ask {
    by: String,
    source: Source,
}

/// What `project` in `dir` needs, as `nuni.lock` says.
pub fn locked(dir: &Path, project: &Manifest, store: &Store) -> Result<Resolved, LoadError> {
    let lock = lock::read(dir)?;
    let differs = |why: String| {
        LoadError(format!(
            "{} does not fit {}: {why}. `nuni update --lock` writes it again.",
            dir.join(lock::FILE).display(),
            crate::manifest::FILE
        ))
    };
    let versions = lock.iter().filter_map(|(name, l)| match l.wanted {
        Wanted::Version(v) => Some((name.clone(), v)),
        Wanted::Rev(_) => None,
    });
    let versions: BTreeMap<String, Version> = versions.collect();
    let get = |name: &str, url: &str, wanted: &Wanted| {
        let l = lock.get(name).filter(|l| l.url == url && l.wanted == *wanted);
        let l = l.ok_or_else(|| differs(format!("it does not have {name} {wanted} from {url}")))?;
        let found = store.get(name, url, &l.rev, version(wanted), Some(&l.hash));
        let (dir, _) = found.map_err(LoadError)?;
        Ok(State { dir, locked: Some(l.clone()) })
    };
    let Walked { found, asked, problem } = walk(dir, project, &versions, &get);
    if let Some(problem) = problem {
        return Err(problem);
    }
    if let Some(name) = lock.keys().find(|n| !found.packages.iter().any(|p| p.name == **n)) {
        return Err(differs(format!("nothing needs {name}")));
    }
    let other = versions.iter().find(|(name, v)| asked.get(*name).is_some_and(|a| a != *v));
    if let Some((name, v)) = other {
        return Err(differs(format!("it has {name} {v}, and {} is asked for", asked[name])));
    }
    Ok(found)
}

/// What `project` in `dir` needs, from what its repositories have now, and the lock that says so.
pub fn fresh(dir: &Path, project: &Manifest, store: &Store) -> Result<(Resolved, Lock), LoadError> {
    let before = lock::read(dir)?;
    let get = |name: &str, url: &str, wanted: &Wanted| {
        // What is locked stays at its commit, whatever became of the tag.
        let kept = before.get(name).filter(|l| l.url == url && l.wanted == *wanted);
        let rev = match (kept, wanted) {
            (Some(l), _) => l.rev.clone(),
            (None, Wanted::Rev(rev)) => rev.clone(),
            (None, Wanted::Version(v)) => {
                let versions = git::versions(url).map_err(LoadError)?;
                let tag = versions.into_iter().find(|f| f.0 == *v);
                let (_, _, rev) = tag.ok_or_else(|| {
                    LoadError(format!("{name} has no version {v}: {url} has no such tag"))
                })?;
                rev
            }
        };
        let hash = kept.map(|l| l.hash.as_str());
        let (dir, hash) = store.get(name, url, &rev, version(wanted), hash).map_err(LoadError)?;
        let locked = Locked { url: url.to_owned(), wanted: wanted.clone(), rev, hash };
        Ok(State { dir, locked: Some(locked) })
    };
    let mut versions = BTreeMap::new();
    // Each round learns what the versions of the one before ask for. That can go round only if
    // packages that need each other also ask for less in a later version.
    for _ in 0..100 {
        let Walked { found, asked, problem } = walk(dir, project, &versions, &get);
        if asked == versions {
            if let Some(problem) = problem {
                return Err(problem);
            }
            let lock =
                found.packages.iter().filter_map(|p| Some((p.name.clone(), p.locked.clone()?)));
            let lock = lock.collect();
            return Ok((found, lock));
        }
        versions = asked;
    }
    Err(LoadError(
        "some of these packages need each other, and which version each asks for never settles: ask for a later version of one of them in this project".to_owned(),
    ))
}

fn version(wanted: &Wanted) -> Option<Version> {
    match wanted {
        Wanted::Version(v) => Some(*v),
        Wanted::Rev(_) => None,
    }
}

type Get<'a> = &'a dyn Fn(&str, &str, &Wanted) -> Result<State, LoadError>;

/// What [`walk`] finds.
struct Walked {
    found: Resolved,
    /// The highest version that is asked for of each package.
    asked: BTreeMap<String, Version>,
    /// The first thing that is wrong. It stands only if `asked` is what was assumed: another
    /// version can be without it.
    problem: Option<LoadError>,
}

/// Every package `project` needs if those in `versions` are at these versions.
fn walk(
    dir: &Path,
    project: &Manifest,
    versions: &BTreeMap<String, Version>,
    get: Get<'_>,
) -> Walked {
    let mut problem: Option<LoadError> = None;
    let mut wrong = |e: LoadError| {
        problem.get_or_insert(e);
    };
    let mut packages: Vec<Found> = Vec::new();
    let mut asks: Vec<Vec<Ask>> = Vec::new();
    let own: BTreeMap<&str, &Source> =
        project.all().map(|d| (d.name.as_str(), &d.source)).collect();
    // What stands for a package everywhere: the project says exactly what it takes.
    let fixed = |name: &str| {
        own.get(name)
            .filter(|s| matches!(s, Source::Path(_) | Source::Git { wanted: Wanted::Rev(_), .. }))
    };
    let mut direct = Vec::new();
    // `None` is the project.
    let mut next: Option<usize> = None;
    loop {
        let (by, base, deps, fetched) = match next {
            None => (project.name.clone(), dir.to_owned(), project.all().cloned().collect(), false),
            Some(i) => {
                let p = &packages[i];
                (p.name.clone(), p.dir.clone(), p.manifest.dependencies.clone(), p.locked.is_some())
            }
        };
        let deps: Vec<Dependency> = deps;
        for d in deps {
            let i = match packages.iter().position(|p| p.name == d.name) {
                Some(i) => i,
                None => {
                    let state = match fixed(&d.name) {
                        _ if d.name == project.name => Err(LoadError(format!(
                            "{by} depends on {}, which is this project",
                            d.name
                        ))),
                        Some(source) => state(&d.name, source, dir, versions, get),
                        None if fetched && matches!(d.source, Source::Path(_)) => {
                            Err(LoadError(format!(
                                "{by} is from a repository and depends on {} in a directory, which nobody else has",
                                d.name
                            )))
                        }
                        None => state(&d.name, &d.source, &base, versions, get),
                    };
                    let package = state.and_then(|state| found(&d.name, state));
                    packages.push(package.unwrap_or_else(|e| {
                        wrong(e);
                        nothing(&d.name)
                    }));
                    asks.push(Vec::new());
                    packages.len() - 1
                }
            };
            // A directory is the same however it is written.
            let source = match d.source {
                Source::Path(path) => {
                    let path = base.join(path);
                    Source::Path(path.canonicalize().unwrap_or(path).display().to_string())
                }
                git => git,
            };
            asks[i].push(Ask { by: by.clone(), source });
            match next {
                None => direct.push(i),
                Some(n) => packages[n].deps.push(i),
            }
        }
        let n = next.map_or(0, |n| n + 1);
        if n == packages.len() {
            break;
        }
        next = Some(n);
    }
    let mut asked = BTreeMap::new();
    for (p, asks) in packages.iter().zip(&asks).filter(|(p, _)| fixed(&p.name).is_none()) {
        let versions = asks.iter().filter_map(|a| match &a.source {
            Source::Git { wanted, .. } => version(wanted),
            Source::Path(_) => None,
        });
        if let Some(v) = versions.max() {
            asked.insert(p.name.clone(), v);
        }
        if let Err(e) = agreed(&p.name, asks) {
            wrong(e);
        }
    }
    if let Err(e) = acyclic(&packages) {
        wrong(e);
    }
    let mut todo = direct[..project.dependencies.len()].to_vec();
    while let Some(i) = todo.pop() {
        if std::mem::replace(&mut packages[i].dev, false) {
            todo.extend(&packages[i].deps);
        }
    }
    Walked { found: Resolved { packages, direct }, asked, problem }
}

/// Package `name` as `source` has it, in a project or package in `base`.
fn state(
    name: &str,
    source: &Source,
    base: &Path,
    versions: &BTreeMap<String, Version>,
    get: Get<'_>,
) -> Result<State, LoadError> {
    match source {
        Source::Path(path) => {
            let dir = base.join(path);
            let dir = dir
                .canonicalize()
                .map_err(|e| LoadError(format!("{name} should be in {}: {e}", dir.display())))?;
            Ok(State { dir, locked: None })
        }
        Source::Git { url, wanted } => {
            let wanted = match (wanted, versions.get(name)) {
                (Wanted::Version(asked), Some(v)) => Wanted::Version(*v.max(asked)),
                _ => wanted.clone(),
            };
            get(name, url, &wanted)
        }
    }
}

/// Stands for package `name`, which cannot be had.
fn nothing(name: &str) -> Found {
    let manifest = Manifest {
        name: name.to_owned(),
        nuni: None,
        exposed: Vec::new(),
        dependencies: Vec::new(),
        dev_dependencies: Vec::new(),
    };
    let dir = PathBuf::new();
    Found { name: name.to_owned(), dir, manifest, locked: None, deps: Vec::new(), dev: true }
}

fn found(name: &str, state: State) -> Result<Found, LoadError> {
    let manifest = Manifest::read(&state.dir)?;
    let place = || state.dir.display();
    if manifest.name != name {
        return Err(LoadError(format!(
            "{} is the package {}, and it is asked for as {name}",
            place(),
            manifest.name
        )));
    }
    if manifest.exposed.is_empty() {
        return Err(LoadError(format!("{name} in {} exposes no modules", place())));
    }
    let State { dir, locked } = state;
    Ok(Found { name: name.to_owned(), dir, manifest, locked, deps: Vec::new(), dev: true })
}

/// That one package `name` can be what all of `asks` want.
fn agreed(name: &str, asks: &[Ask]) -> Result<(), LoadError> {
    let first = &asks[0];
    let differs = asks.iter().find_map(|ask| {
        let how = match (&first.source, &ask.source) {
            (a, b) if a == b => return None,
            (Source::Git { url: a, wanted: v }, Source::Git { url: b, wanted: w }) if a == b => {
                match (v, w) {
                    (Wanted::Version(v), Wanted::Version(w)) if v.is_like(*w) => return None,
                    (Wanted::Version(_), Wanted::Version(_)) => {
                        "versions work alike only if the first number that is not 0 is the same"
                    }
                    _ => "these are different states of it",
                }
            }
            _ => "it is asked for from two places",
        };
        Some((ask, how))
    });
    let Some((other, how)) = differs else { return Ok(()) };
    let say = |a: &Ask| match &a.source {
        Source::Path(path) => format!("    {} wants {path}", a.by),
        Source::Git { url, wanted } => format!("    {} wants {wanted} from {url}", a.by),
    };
    Err(LoadError(format!(
        "a program has one {name}, and {how}:\n\n{}\n{}\n\nWhat this project itself takes, with a `path` or a `rev`, is used by all.",
        say(first),
        say(other)
    )))
}

/// That no package needs itself.
fn acyclic(packages: &[Found]) -> Result<(), LoadError> {
    let edges: Vec<Vec<u32>> =
        packages.iter().map(|p| p.deps.iter().map(|&d| d as u32).collect()).collect();
    match nuni_base::graph::sccs(&edges).cycles().next() {
        None => Ok(()),
        Some(cycle) => {
            let names: Vec<&str> =
                cycle.iter().map(|&i| packages[i as usize].name.as_str()).collect();
            Err(LoadError(format!("these packages need each other: {}", names.join(", "))))
        }
    }
}
