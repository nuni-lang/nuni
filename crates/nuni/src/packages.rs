//! `nuni add`, `remove`, `update` and `tree`: what a project depends on.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use nuni_project::git::{self, Store};
use nuni_project::manifest::{self, Dependency, Source, TooNew, Wanted};
use nuni_project::resolve::{self, Found, Resolved};
use nuni_project::{Manifest, Version, lock};

use super::{Output, USAGE, project_at, store};

/// The project around here.
struct Here {
    dir: PathBuf,
    text: String,
    project: Manifest,
    store: Store,
}

impl Here {
    fn new() -> Result<Here, String> {
        let dir = project_at(Path::new(".")).map_err(|e| e.to_string())?;
        let dir = dir.unwrap_or_else(|| ".".into());
        let text = manifest::text(&dir).map_err(|e| e.0)?;
        let project = Manifest::read(&dir).map_err(|e| e.0)?;
        Ok(Here { dir, text, project, store: store()? })
    }

    /// Makes `text` the project's manifest, with the lock that belongs to it, if all it needs can be
    /// had. Until then nothing is written.
    fn write(&self, text: &str) -> Result<(Manifest, Resolved), String> {
        let project = Manifest::parse(text)?;
        let (found, lock) = resolve::fresh(&self.dir, &project, &self.store).map_err(|e| e.0)?;
        // Each is there in full before either takes its place.
        let lock = (!lock.is_empty()).then(|| lock::text(&lock));
        let locked = New::write(&self.dir.join(lock::FILE), lock.as_deref())?;
        let listed = New::write(&self.dir.join(manifest::FILE), Some(text))?;
        // Fetching takes a while, and an editor may have been faster.
        if manifest::text(&self.dir).map_err(|e| e.0)? != self.text {
            return Err(format!(
                "{} was changed meanwhile: nothing is written, so run this again",
                self.dir.join(manifest::FILE).display()
            ));
        }
        listed.place()?;
        if let Err(e) = locked.place() {
            New::write(&self.dir.join(manifest::FILE), Some(&self.text))?.place()?;
            return Err(e);
        }
        Ok((project, found))
    }
}

/// What a file is to be, in one beside it.
struct New {
    file: PathBuf,
    beside: Option<PathBuf>,
    /// Whether there is to be no file.
    remove: bool,
}

impl New {
    fn write(file: &Path, text: Option<&str>) -> Result<New, String> {
        // One that is a link stays one.
        let file = match text {
            Some(_) => file.canonicalize().unwrap_or_else(|_| file.to_owned()),
            None => file.to_owned(),
        };
        let error = |e: std::io::Error| format!("{}: {e}", file.display());
        let there = file.exists();
        let same = match text {
            Some(text) => there && std::fs::read(&file).map_err(error)? == text.as_bytes(),
            None => !there,
        };
        let mut new = New { file: file.clone(), beside: None, remove: !same && text.is_none() };
        if same {
            return Ok(new);
        }
        if there {
            // Whether it may be written; nothing is, yet.
            std::fs::OpenOptions::new().append(true).open(&file).map_err(error)?;
        }
        if let Some(text) = text {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let beside = file.with_file_name(format!(".{name}.{}", std::process::id()));
            new.beside = Some(beside.clone());
            std::fs::write(&beside, text).map_err(error)?;
            if there {
                let mode = std::fs::metadata(&file).map_err(error)?.permissions();
                std::fs::set_permissions(&beside, mode).map_err(error)?;
            }
        }
        Ok(new)
    }

    fn place(mut self) -> Result<(), String> {
        let done = match self.beside.take() {
            Some(beside) => std::fs::rename(beside, &self.file),
            None if self.remove => std::fs::remove_file(&self.file),
            None => Ok(()),
        };
        done.map_err(|e| format!("{}: {e}", self.file.display()))
    }
}

impl Drop for New {
    fn drop(&mut self) {
        if let Some(beside) = &self.beside {
            let _ = std::fs::remove_file(beside);
        }
    }
}

pub(super) fn add(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let (dev, rest): (Vec<&str>, Vec<&str>) = args.iter().partition(|&&a| a == "--dev");
    let (place, version) = match rest[..] {
        [place] if !place.starts_with('-') => (place, None),
        [place, v] if !place.starts_with('-') => {
            let version = Version::parse(v.strip_prefix('v').unwrap_or(v));
            (place, Some(version.ok_or_else(|| format!("add: {v} is no version, such as 1.2.0"))?))
        }
        _ => return Err(format!("add: the directory or the address of a package\n{USAGE}")),
    };
    let here = Here::new()?;
    let mut later = String::new();
    let (source, dir) = if Path::new(place).is_dir() {
        if version.is_some() {
            return Err("add: a directory has no versions".into());
        }
        let full = |p: &Path| p.canonicalize().map_err(|e| format!("{}: {e}", p.display()));
        let dir = full(Path::new(place))?;
        let path = relative(&full(&here.dir)?, &dir);
        (Source::Path(path.display().to_string()), dir)
    } else {
        // As one copies it from a page.
        let bare = !place.contains(':') && place.split('/').next().is_some_and(|h| h.contains('.'));
        let url = if bare && !place.starts_with('.') {
            format!("https://{place}")
        } else {
            place.to_owned()
        };
        manifest::check_url(&url).map_err(|e| format!("add: {place} is no directory, and {e}"))?;
        let versions = git::versions(&url)?;
        // Its name is in it.
        let look = |rev: &str, version| here.store.look(&url, rev, version);
        let (wanted, dir) = match version {
            Some(v) => {
                let found = versions.iter().find(|f| f.0 == v);
                let found = found.ok_or_else(|| format!("add: {url} has no version {v}"))?;
                (Wanted::Version(v), look(&found.2, version)?)
            }
            None if versions.is_empty() => {
                let rev = git::head(&url)?;
                let dir = look(&rev, None)?;
                (Wanted::Rev(rev), dir)
            }
            None => {
                let newest = versions.iter().rev().map(|f| (f.0, f.2.as_str()));
                let (v, dir) = fitting(newest, &mut later, |v, rev| look(rev, Some(v)))?
                    .map_err(|e| format!("add: {e}"))?;
                (Wanted::Version(v), dir)
            }
        };
        (Source::Git { url, wanted }, dir)
    };
    let package = Manifest::read(&dir).map_err(|e| e.0)?;
    if package.exposed.is_empty() {
        return Err(format!(
            "add: {} exposes no modules, so there is nothing to use of it",
            package.name
        ));
    }
    let before = here.project.all().find(|d| d.name == package.name);
    let modules = before.map(|d| d.modules.clone()).unwrap_or_default();
    let asked = state(&source);
    let d = Dependency { name: package.name, source, modules };
    let (_, found) = here.write(&manifest::with(&here.text, &d, !dev.is_empty())?)?;
    let package = found.packages.iter().find(|p| p.name == d.name).expect("it was added");
    let now = match (&d.source, &package.locked) {
        (Source::Git { wanted, .. }, Some(l)) if l.wanted != *wanted => {
            format!(", which is {} here, as another package asks for that", l.wanted)
        }
        _ => String::new(),
    };
    let modules = package.manifest.exposed.join(", ");
    outln!(o, "Added {} {asked}{now}. Its modules: {modules}.", d.name);
    out!(o, "{later}");
    Ok(ExitCode::SUCCESS)
}

/// The first of `versions` that works with this nuni, and where `get` puts it. `later` is told of
/// those before it. There is at least one.
fn fitting<'a>(
    versions: impl Iterator<Item = (Version, &'a str)>,
    later: &mut String,
    get: impl Fn(Version, &str) -> Result<PathBuf, String>,
) -> Result<Result<(Version, PathBuf), TooNew>, String> {
    let mut newest = None;
    for (v, rev) in versions {
        let dir = get(v, rev)?;
        let Some(package) = manifest::too_new(&manifest::text(&dir).map_err(|e| e.0)?) else {
            return Ok(Ok((v, dir)));
        };
        if newest.is_none() {
            let _ = writeln!(
                later,
                "{} {v} is there too, and needs nuni {} or later.",
                package.name, package.needs
            );
            newest = Some(package);
        }
    }
    Ok(Err(newest.expect("at least one version")))
}

pub(super) fn remove(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let [name] = args else { return Err(format!("remove: which package?\n{USAGE}")) };
    let here = Here::new()?;
    let (_, found) = here.write(&manifest::without(&here.text, name)?)?;
    let still = found.packages.iter().any(|p| p.name == *name);
    let still = if still { ", and another package still needs it" } else { "" };
    outln!(o, "Removed {name}{still}.");
    Ok(ExitCode::SUCCESS)
}

pub(super) fn update(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let (only, name) = match args {
        [] => (false, None),
        ["--lock"] => (true, None),
        [name] if !name.starts_with('-') => (false, Some(*name)),
        _ => return Err(format!("update: a package, or --lock\n{USAGE}")),
    };
    let here = Here::new()?;
    if let Some(name) = name
        && !here.project.all().any(|d| d.name == name)
    {
        let known = here.project.all().map(|d| d.name.as_str());
        return Err(format!("update: {}", manifest::no_dependency(name, known)));
    }
    let mut text = here.text.clone();
    let mut said = String::new();
    let mut later = String::new();
    let dev = here.project.dependencies.len();
    let wanted =
        here.project.all().enumerate().filter(|(_, d)| !only && name.is_none_or(|n| n == d.name));
    for (i, d) in wanted {
        let Source::Git { url, wanted: Wanted::Version(now) } = &d.source else { continue };
        let versions = git::versions(url)?;
        let newest = versions.iter().rev().map(|f| (f.0, f.2.as_str()));
        let mut like = newest.clone().filter(|(v, _)| v.is_like(*now) && v > now).peekable();
        // If all of those are for a later nuni, it stays.
        if like.peek().is_some()
            && let Ok((v, _)) = fitting(like, &mut later, |v, rev| {
                Ok(here.store.get(&d.name, url, rev, Some(v), None)?.0)
            })?
        {
            let source = Source::Git { url: url.clone(), wanted: Wanted::Version(v) };
            text = manifest::with(&text, &Dependency { source, ..d.clone() }, i >= dev)?;
            let _ = writeln!(said, "{} {now} -> {v}", d.name);
        }
        if let Some(v) = newest.clone().next().map(|f| f.0).filter(|v| v > now && !v.is_like(*now))
        {
            let _ = writeln!(
                later,
                "{} {v} is there too: `nuni add {}{url}` takes it. It may not work as {now} does.",
                d.name,
                if i >= dev { "--dev " } else { "" }
            );
        }
    }
    here.write(&text)?;
    if said.is_empty() && !only {
        said.push_str("Everything is up to date.\n");
    }
    out!(o, "{said}{later}");
    Ok(ExitCode::SUCCESS)
}

pub(super) fn tree(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    if !args.is_empty() {
        return Err(format!("tree: takes no arguments\n{USAGE}"));
    }
    let here = Here::new()?;
    let found = resolve::locked(&here.dir, &here.project, &here.store).map_err(|e| e.0)?;
    outln!(o, "{}", here.project.name);
    let tests = here.project.dependencies.len();
    let mut shown = Vec::new();
    for (n, &i) in found.direct.iter().enumerate() {
        branch(&found.packages, i, 1, if n >= tests { ", for tests" } else { "" }, &mut shown, o);
    }
    Ok(ExitCode::SUCCESS)
}

/// Package `i` and what it needs, unless that is above.
fn branch(
    all: &[Found],
    i: usize,
    depth: usize,
    why: &str,
    shown: &mut Vec<usize>,
    o: &mut Output,
) {
    let p = &all[i];
    let state = match &p.locked {
        Some(l) => l.wanted.to_string(),
        None => {
            let here = std::env::current_dir().unwrap_or_default();
            relative(&here, &p.dir).display().to_string()
        }
    };
    let again = shown.contains(&i) && !p.deps.is_empty();
    let more = if again { " (see above)" } else { "" };
    outln!(o, "{:1$}{2} {state}{why}{more}", "", depth * 2, p.name);
    if !shown.contains(&i) {
        shown.push(i);
        for &d in &p.deps {
            branch(all, d, depth + 1, "", shown, o);
        }
    }
}

fn state(source: &Source) -> String {
    match source {
        Source::Path(path) => format!("from {path}"),
        Source::Git { wanted: Wanted::Version(v), .. } => v.to_string(),
        Source::Git { wanted, .. } => format!("at commit {wanted}, as it has no versions"),
    }
}

/// The way from the directory `from` to `to`, both in full.
fn relative(from: &Path, to: &Path) -> PathBuf {
    let same = from.components().zip(to.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().skip(same).map(|_| "..");
    let way: PathBuf = up
        .map(Path::new)
        .chain(to.components().skip(same).map(|c| Path::new(c.as_os_str())))
        .collect();
    if way.as_os_str().is_empty() { ".".into() } else { way }
}
