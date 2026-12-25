//! `nuni.toml`: what a project is called, what it exposes and what it depends on.
//!
//! ```toml
//! [project]
//! name = "brielov/router"
//! exposed = ["Router"]             # for a package others use
//!
//! [dependencies]
//! "brielov/path" = { git = "https://github.com/brielov/path", version = "1.2.0" }
//! "brielov/util" = { path = "../util", modules = { Util = "Tools" } }
//!
//! [dev-dependencies]               # for tests/ and benchmarks/
//! ```
//!
//! Every key is known: a misspelt one is an error.

use std::path::Path;

use crate::toml::{self, Entry, Value, quote};
use crate::{LoadError, core_library, test_library};

/// Its file name.
pub const FILE: &str = "nuni.toml";

const DEPENDENCIES: &str = "dependencies";
const DEV_DEPENDENCIES: &str = "dev-dependencies";

/// A package version, `major.minor.patch`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Parses `1.0.5`: three numbers, written the one way there is.
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = s.split('.').map(|p| p.parse::<u32>().ok().filter(|n| n.to_string() == p));
        let v = Version(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What a project wants of a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// This version, or a later one before the next major version.
    Version(Version),
    /// This commit, by its full name.
    Rev(String),
}

impl std::fmt::Display for Wanted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Wanted::Version(v) => v.fmt(f),
            Wanted::Rev(rev) => f.write_str(&rev[..12]),
        }
    }
}

/// Where a dependency is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A directory, relative to the project's.
    Path(String),
    /// A repository, and what of it.
    Git {
        /// As `git` takes it.
        url: String,
        /// Which state of it.
        wanted: Wanted,
    },
}

/// A dependency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    /// `owner/name`.
    pub name: String,
    /// Where it is.
    pub source: Source,
    /// The modules that get another name here: what it calls one, and what this project does.
    pub modules: Vec<(String, String)>,
}

impl Dependency {
    /// Its value in the file.
    fn value(&self) -> String {
        let mut fields = match &self.source {
            Source::Path(path) => vec![format!("path = {}", quote(path))],
            Source::Git { url, wanted } => {
                let wanted = match wanted {
                    Wanted::Version(v) => format!("version = \"{v}\""),
                    Wanted::Rev(rev) => format!("rev = {}", quote(rev)),
                };
                vec![format!("git = {}", quote(url)), wanted]
            }
        };
        if !self.modules.is_empty() {
            let names = self.modules.iter().map(|(theirs, ours)| {
                // Any other needs quotes: a dotted one would be a table.
                let bare = theirs.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
                let key = if bare { theirs.clone() } else { quote(theirs) };
                format!("{key} = {}", quote(ours))
            });
            fields.push(format!("modules = {{ {} }}", names.collect::<Vec<_>>().join(", ")));
        }
        format!("{{ {} }}", fields.join(", "))
    }
}

/// A parsed `nuni.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// `owner/name` for a package, any one part for a program.
    pub name: String,
    /// The modules others may import.
    pub exposed: Vec<String>,
    /// What its modules use, in order.
    pub dependencies: Vec<Dependency>,
    /// What only its tests and benchmarks use.
    pub dev_dependencies: Vec<Dependency>,
}

impl Manifest {
    /// The project in `dir`.
    pub fn read(dir: &Path) -> Result<Manifest, LoadError> {
        Self::parse(&text(dir)?).map_err(|e| at_file(dir, &e))
    }

    /// The manifest `text` is.
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut m = Manifest {
            name: String::new(),
            exposed: Vec::new(),
            dependencies: Vec::new(),
            dev_dependencies: Vec::new(),
        };
        for e in toml::parse(text)? {
            let line = e.line;
            m.take(e).map_err(|e| format!("line {line}: {e}"))?;
        }
        if m.name.is_empty() {
            return Err("`[project]` has no `name`".to_owned());
        }
        let twice =
            m.dependencies.iter().find(|d| m.dev_dependencies.iter().any(|e| e.name == d.name));
        if let Some(d) = twice {
            return Err(format!("{} is in both tables of dependencies", d.name));
        }
        Ok(m)
    }

    fn take(&mut self, e: Entry) -> Result<(), String> {
        match (e.table.as_str(), e.key.as_str(), e.value) {
            ("project", "name", Value::String(name)) => {
                let (owner, last) = name.split_once('/').unwrap_or(("a", &name));
                if !name_part(owner) || !name_part(last) {
                    return Err(format!(
                        "`{name}` is no name: a part or `owner/name`, of lowercase letters, digits and `-`"
                    ));
                }
                let own = [core_library::NAME, test_library::NAME];
                if reserved(&name) && !own.contains(&name.as_str()) {
                    return Err(format!("`{owner}/…` is kept for what is part of nuni"));
                }
                self.name = name;
            }
            ("project", "name", _) => return Err("`name` is a string".into()),
            ("project", "exposed", value) => {
                let names = match value {
                    Value::Array(items) => items
                        .into_iter()
                        .map(|v| if let Value::String(s) = v { Some(s) } else { None })
                        .collect(),
                    _ => None,
                };
                self.exposed = names.ok_or("`exposed` is a list of module names in quotes")?;
                if let Some(name) = self.exposed.iter().find(|n| !module_name(n)) {
                    return Err(format!("`{name}` is no name of a module"));
                }
            }
            ("project", key, _) => {
                return Err(format!("unknown key `{key}`: there are `name` and `exposed`"));
            }
            (DEPENDENCIES, name, value) => self.dependencies.push(dependency(name, value)?),
            (DEV_DEPENDENCIES, name, value) => self.dev_dependencies.push(dependency(name, value)?),
            ("", key, _) => return Err(format!("`{key}` is in no table, such as `[project]`")),
            (table, ..) => return Err(format!("unknown table `[{table}]`")),
        }
        Ok(())
    }

    /// Every dependency, those of the tests last.
    pub fn all(&self) -> impl Iterator<Item = &Dependency> {
        self.dependencies.iter().chain(&self.dev_dependencies)
    }
}

/// The text of the file in `dir`.
pub fn text(dir: &Path) -> Result<String, LoadError> {
    let file = dir.join(FILE);
    std::fs::read_to_string(&file).map_err(|e| {
        let elm = dir.join("elm.json").exists() && e.kind() == std::io::ErrorKind::NotFound;
        LoadError(match elm {
            true => format!(
                "{} is an Elm project. nuni reads {FILE}, which needs a name at least:\n\n    [project]\n    name = \"my-program\"\n",
                dir.display()
            ),
            false => format!("{}: {e}", file.display()),
        })
    })
}

pub(crate) fn at_file(dir: &Path, e: &str) -> LoadError {
    LoadError(format!("{}: {e}", dir.join(FILE).display()))
}

/// `text`, a manifest, with `d` among its dependencies, or those of the tests with `dev`: in place
/// of what is there under its name, or after the others. The rest stays as it is written.
pub fn with(text: &str, d: &Dependency, dev: bool) -> Result<String, String> {
    let table = if dev { DEV_DEPENDENCIES } else { DEPENDENCIES };
    let entries = toml::parse(text)?;
    let ours = |e: &&Entry| [DEPENDENCIES, DEV_DEPENDENCIES].contains(&e.table.as_str());
    if let Some(e) = entries.iter().filter(ours).find(|e| e.key == d.name) {
        if e.table == table {
            return Ok(format!("{}{}{}", &text[..e.at.start], d.value(), &text[e.at.end..]));
        }
        // It moves with what is said about it.
        let said = text[e.at.end..].lines().next().unwrap_or_default();
        return insert(&without(text, &d.name)?, d, table, said);
    }
    insert(text, d, table, "")
}

/// `text` with `d` at the end of `table`, and `said` after it on its line.
fn insert(text: &str, d: &Dependency, table: &str, said: &str) -> Result<String, String> {
    let entries = toml::parse(text)?;
    let line = format!("{} = {}{said}\n", quote(&d.name), d.value());
    let end_of_line = |at: usize| text[at..].find('\n').map_or(text.len(), |n| at + n + 1);
    let header = || {
        let mut at = 0;
        text.split_inclusive('\n').find_map(|l| {
            at += l.len();
            let name = l.trim_start().strip_prefix('[')?.split_once(']')?.0;
            (name.trim() == table).then_some(at)
        })
    };
    let last = entries.iter().rfind(|e| e.table == table).map(|e| end_of_line(e.at.end));
    Ok(match last.or_else(header) {
        Some(at) => {
            let gap = if text[..at].ends_with('\n') { "" } else { "\n" };
            format!("{}{gap}{line}{}", &text[..at], &text[at..])
        }
        None => {
            let gap = if text.ends_with('\n') { "\n" } else { "\n\n" };
            format!("{text}{gap}[{table}]\n{line}")
        }
    })
}

/// `text`, a manifest, without the dependency `name`.
pub fn without(text: &str, name: &str) -> Result<String, String> {
    let entries = toml::parse(text)?;
    let ours = |e: &&Entry| [DEPENDENCIES, DEV_DEPENDENCIES].contains(&e.table.as_str());
    let e = entries.iter().filter(ours).find(|e| e.key == name);
    let e = e.ok_or_else(|| format!("{name} is no dependency of this project"))?;
    let start = text[..e.at.start].rfind('\n').map_or(0, |n| n + 1);
    let end = text[e.at.end..].find('\n').map_or(text.len(), |n| e.at.end + n + 1);
    Ok(format!("{}{}", &text[..start], &text[end..]))
}

fn dependency(name: &str, value: Value) -> Result<Dependency, String> {
    match name.split_once('/') {
        Some((owner, last)) if name_part(owner) && name_part(last) => {}
        _ => return Err(format!("`{name}` is no name of a package, `owner/name`")),
    }
    if reserved(name) {
        return Err(format!("{name} is part of nuni: nothing has to depend on it"));
    }
    let Value::Table(fields) = value else {
        return Err(
            "a dependency is `{ path = \"…\" }` or `{ git = \"…\", version = \"…\" }`".into()
        );
    };
    let (mut path, mut git, mut version, mut rev) = (None, None, None, None);
    let mut modules = Vec::new();
    for (key, value) in fields {
        let slot = match key.as_str() {
            "path" => &mut path,
            "git" => &mut git,
            "version" => &mut version,
            "rev" => &mut rev,
            "modules" => {
                let Value::Table(names) = value else {
                    return Err("`modules` is `{ Theirs = \"Ours\" }`".into());
                };
                for (theirs, ours) in names {
                    let Value::String(ours) = ours else {
                        return Err(format!("the name for `{theirs}` is a string"));
                    };
                    if let Some(name) = [&theirs, &ours].into_iter().find(|n| !module_name(n)) {
                        return Err(format!("`{name}` is no name of a module"));
                    }
                    modules.push((theirs, ours));
                }
                continue;
            }
            _ => return Err(format!("unknown key `{key}` for a dependency")),
        };
        let Value::String(s) = value else { return Err(format!("`{key}` is a string")) };
        if slot.replace(s).is_some() {
            return Err(format!("`{key}` is given twice"));
        }
    }
    let source = match (path, git, version, rev) {
        (Some(path), None, None, None) => Source::Path(path),
        (None, Some(url), version, rev) => {
            check_url(&url)?;
            let wanted = match (version, rev) {
                (Some(v), None) => Wanted::Version(
                    Version::parse(&v)
                        .ok_or_else(|| format!("`{v}` is no version, such as 1.2.0"))?,
                ),
                (None, Some(rev)) => {
                    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
                    if !matches!(rev.len(), 40 | 64) || !rev.bytes().all(hex) {
                        return Err(format!("`{rev}` is not the full name of a commit"));
                    }
                    Wanted::Rev(rev)
                }
                _ => return Err("a repository needs a `version` or a `rev`, one of them".into()),
            };
            Source::Git { url, wanted }
        }
        _ => return Err("a dependency has a `path`, or `git` and a `version` or `rev`".into()),
    };
    Ok(Dependency { name: name.to_owned(), source, modules })
}

/// Whether `url` is one `git` reaches safely: over https or ssh, or on this machine.
pub fn check_url(url: &str) -> Result<(), String> {
    let plain = !url.is_empty() && !url.contains(|c: char| c.is_control() || c.is_whitespace());
    let scheme = ["https://", "ssh://", "file:///"].iter().any(|s| url.starts_with(s));
    let ssh = |url: &str| {
        let part = |s: &str| {
            !s.starts_with('-')
                && !s.is_empty()
                && s.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
        };
        url.split_once('@')
            .and_then(|(user, rest)| Some((user, rest.split_once(':')?.0)))
            .is_some_and(|(user, host)| part(user) && part(host))
    };
    if plain && (scheme || ssh(url)) {
        return Ok(());
    }
    Err(format!(
        "`{url}` is no address of a repository: https://…, ssh://…, git@host:… or file:///…"
    ))
}

/// Whether the owner of package `name` stands for nuni itself (`nuni_driver::parse_options`).
fn reserved(name: &str) -> bool {
    name.split_once('/').is_some_and(|(owner, _)| matches!(owner, "elm" | "elm-explorations"))
}

fn name_part(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn module_name(s: &str) -> bool {
    s.split('.').all(nuni_syntax::unicode::is_upper_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REV: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn reads_what_it_writes() {
        let text = format!(
            "[project]\nname = 'me/app'\nexposed = [\"A\", \"A.B\"]\n\n[dependencies]\n\"me/a\" = {{ path = \"../a\" }}\n\
             \"me/b\" = {{ git = \"https://x.y/b\", version = \"1.2.0\", modules = {{ Csv = \"Other\", \"A.B\" = \"C\", \"Élan\" = \"E\" }} }}\n\
             [dev-dependencies]\n\"me/c\" = {{ git = \"git@x.y:me/c.git\", rev = \"{REV}\" }}\n"
        );
        let m = Manifest::parse(&text).unwrap();
        assert_eq!(
            (m.name.as_str(), &m.exposed[..]),
            ("me/app", &["A".to_owned(), "A.B".into()][..])
        );
        let mut again = "[project]\nname = \"me/app\"\nexposed = ['A', 'A.B']".to_owned();
        for d in &m.dependencies {
            again = with(&again, d, false).unwrap();
        }
        again = with(&again, &m.dev_dependencies[0], true).unwrap();
        assert_eq!(Manifest::parse(&again).unwrap(), m);
    }

    #[test]
    fn edits_leave_the_rest_alone() {
        let text = "# mine\n[project]\nname = \"app\" # yes\n\n[dependencies] # these\n\"me/a\" = { path = \"../a\" } # why\n\n[dev-dependencies]\n";
        let path = |name: &str, path: &str| Dependency {
            name: name.into(),
            source: Source::Path(path.into()),
            modules: Vec::new(),
        };
        let changed = with(text, &path("me/a", "../b"), false).unwrap();
        assert_eq!(changed, text.replace("../a", "../b"));
        let more = with(text, &path("me/z", "z"), false).unwrap();
        assert_eq!(more, text.replace("# why\n", "# why\n\"me/z\" = { path = \"z\" }\n"));
        assert_eq!(without(&more, "me/z").unwrap(), text);
        let dev = with(text, &path("me/z", "z"), true).unwrap();
        assert_eq!(dev, format!("{text}\"me/z\" = {{ path = \"z\" }}\n"));
        // From one table to the other.
        let moved = Manifest::parse(&with(&more, &path("me/z", "z"), true).unwrap()).unwrap();
        assert_eq!((moved.dependencies.len(), moved.dev_dependencies.len()), (1, 1));
        let moved = with(text, &path("me/a", "../a"), true).unwrap();
        assert!(
            moved.ends_with("[dev-dependencies]\n\"me/a\" = { path = \"../a\" } # why\n"),
            "{moved}"
        );
        assert!(without(text, "me/z").is_err());
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        let app = "[project]\nname = \"a\"\n";
        let dep = |s: &str| format!("{app}[dependencies]\n{s}\n");
        for (text, error) in [
            ("[project]\n".into(), "`[project]` has no `name`"),
            (format!("{app}nmae = \"b\"\n"), "line 3: unknown key `nmae`"),
            ("[project]\nname = \"A\"\n".into(), "line 2: `A` is no name"),
            ("[project]\nname = \"elm/http\"\n".into(), "line 2: `elm/…` is kept"),
            (format!("{app}exposed = [\"a\"]\n"), "line 3: `a` is no name of a module"),
            ("name = \"a\"\n".into(), "line 1: `name` is in no table"),
            (format!("{app}[tools]\nx = 1\n"), "line 4: unknown table `[tools]`"),
            (dep("\"b\" = { path = \"b\" }"), "line 4: `b` is no name of a package"),
            (dep("\"elm/json\" = \"1.0.0\""), "line 4: elm/json is part of nuni"),
            (dep("\"b/c\" = \"1.0.0\""), "line 4: a dependency is `{ path"),
            (dep("\"b/c\" = { git = \"https://x\" }"), "line 4: a repository needs a `version`"),
            (
                dep("\"b/c\" = { git = \"https://x\", version = \"1.02.0\" }"),
                "line 4: `1.02.0` is no version",
            ),
            (
                dep("\"b/c\" = { git = \"https://x\", rev = \"abc\" }"),
                "line 4: `abc` is not the full name",
            ),
            (
                dep("\"b/c\" = { git = \"ext::sh -c x\", version = \"1.0.0\" }"),
                "line 4: `ext::sh -c x` is no address",
            ),
            (
                dep("\"b/c\" = { git = \"http://x\", version = \"1.0.0\" }"),
                "line 4: `http://x` is no address",
            ),
            (
                dep("\"b/c\" = { git = \"-x@y:z\", version = \"1.0.0\" }"),
                "line 4: `-x@y:z` is no address",
            ),
            (
                dep("\"b/c\" = { path = \"x\", version = \"1.0.0\" }"),
                "line 4: a dependency has a `path`, or",
            ),
        ] {
            let found = Manifest::parse(&text).unwrap_err();
            assert!(found.starts_with(error), "{text}: {found}");
        }
    }
}
