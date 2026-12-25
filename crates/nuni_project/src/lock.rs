//! `nuni.lock`: the commit each package from a repository is at, and a hash of what is in it.

use std::collections::BTreeMap;
use std::path::Path;

use crate::LoadError;
use crate::manifest::Wanted;
use crate::toml::{self, Value, quote};

/// Its file name.
pub const FILE: &str = "nuni.lock";

/// A package's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locked {
    /// Its repository.
    pub url: String,
    /// The version it is, or the commit that was asked for.
    pub wanted: Wanted,
    /// The commit.
    pub rev: String,
    /// [`crate::hash::package`] of it.
    pub hash: String,
}

/// Every package from a repository, by name.
pub type Lock = BTreeMap<String, Locked>;

/// The lock in `dir`; one that is not there is empty.
pub fn read(dir: &Path) -> Result<Lock, LoadError> {
    let file = dir.join(FILE);
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Lock::new()),
        Err(e) => return Err(LoadError(format!("{}: {e}", file.display()))),
    };
    parse(&text).map_err(|e| {
        LoadError(format!(
            "{}: {e}. Mend it, or delete it and run `nuni update --lock`: then each version is at the commit its tag has now.",
            file.display()
        ))
    })
}

fn parse(text: &str) -> Result<Lock, String> {
    let mut lock = Lock::new();
    for e in toml::parse(text)? {
        let bad = || format!("line {}: this is not as nuni writes it", e.line);
        let Value::Table(fields) = &e.value else { return Err(bad()) };
        let field = |key: &str| {
            fields.iter().find(|(k, _)| k == key).and_then(|(_, v)| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
        };
        let hex = |s: &String| s.len() >= 40 && s.bytes().all(|b| b.is_ascii_hexdigit());
        let rev = field("rev").filter(hex).ok_or_else(bad)?;
        let wanted = match field("version") {
            Some(v) => Wanted::Version(crate::Version::parse(&v).ok_or_else(bad)?),
            None => Wanted::Rev(rev.clone()),
        };
        let url = field("git").ok_or_else(bad)?;
        let hash = field("sha256").ok_or_else(bad)?;
        lock.insert(e.key, Locked { url, wanted, rev, hash });
    }
    Ok(lock)
}

/// The text of `lock`.
pub fn text(lock: &Lock) -> String {
    let mut out =
        String::from("# `nuni add`, `remove` and `update` write this file.\n\n[packages]\n");
    for (name, l) in lock {
        let version = match &l.wanted {
            Wanted::Version(v) => format!("version = \"{v}\", "),
            Wanted::Rev(_) => String::new(),
        };
        out.push_str(&format!(
            "{} = {{ git = {}, {version}rev = \"{}\", sha256 = \"{}\" }}\n",
            quote(name),
            quote(&l.url),
            l.rev,
            l.hash
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes() {
        let rev = "0123456789abcdef0123456789abcdef01234567".to_owned();
        let locked = |wanted| Locked {
            url: "https://x/y".into(),
            wanted,
            rev: rev.clone(),
            hash: "ab".into(),
        };
        let lock = Lock::from([
            ("a/b".to_owned(), locked(Wanted::Version(crate::Version(1, 2, 3)))),
            ("a/c".to_owned(), locked(Wanted::Rev(rev.clone()))),
        ]);
        assert_eq!(parse(&text(&lock)), Ok(lock));
        assert!(parse("[packages]\n\"a/b\" = { git = \"x\" }\n").is_err());
    }
}
