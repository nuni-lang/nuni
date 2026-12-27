//! Packages in repositories, with the `git` of the machine: its settings say how a private one is
//! reached. What was fetched stays in a directory of its own for each commit.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{Version, hash};

/// Where fetched packages are kept, and whether more may be fetched.
#[derive(Clone, Debug)]
pub struct Store {
    /// A directory for each commit of a package in it: `owner/name/COMMIT`.
    pub root: PathBuf,
    /// Whether the network may be used.
    pub online: bool,
    /// Whether to say on stderr what is being fetched.
    pub tell: bool,
}

impl Store {
    /// Where package `name` at commit `rev` is or would be.
    pub fn place(&self, name: &str, rev: &str) -> PathBuf {
        self.root.join(name).join(rev)
    }

    /// Package `name` of the repository at `url`, at commit `rev`, which is version `version` if it
    /// has one, and its hash, which must be `hash` if one is given. It is fetched if it is not
    /// here, or not as it was fetched.
    pub fn get(
        &self,
        name: &str,
        url: &str,
        rev: &str,
        version: Option<Version>,
        hash: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        let place = self.place(name, rev);
        let found = match kept(&place) {
            Some(found) => found,
            None if !self.online => {
                return Err(match place.is_dir() {
                    true => format!(
                        "the files of {name} in {} were changed: `nuni check` fetches it again",
                        place.display()
                    ),
                    false => format!("{name} is not on this machine yet: `nuni check` fetches it"),
                });
            }
            None => {
                if self.tell {
                    eprintln!("nuni: fetching {name} from {url}");
                }
                self.fetched(url, rev, version, Some(name))?.1
            }
        };
        if hash.is_some_and(|h| h != found) {
            return Err(format!(
                "{name} from {url} is not what nuni.lock says: its content was changed under the same commit"
            ));
        }
        Ok((place, found))
    }

    /// Commit `rev` of the repository at `url`, whose package has a name yet to be read.
    pub fn look(&self, url: &str, rev: &str, version: Option<Version>) -> Result<PathBuf, String> {
        if self.tell {
            eprintln!("nuni: fetching {url}");
        }
        Ok(self.fetched(url, rev, version, None)?.0)
    }

    /// Fetches commit `rev` to its place, by its package's name, and gives that and the hash.
    fn fetched(
        &self,
        url: &str,
        rev: &str,
        version: Option<Version>,
        name: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        let own = self.root.join(format!(".{}-{}", std::process::id(), &rev[..12]));
        let old = own.with_extension("old");
        let clear = || {
            let _ = std::fs::remove_dir_all(&own);
            let _ = std::fs::remove_dir_all(&old);
        };
        clear();
        let made = self.fetch(&own, url, rev, version).and_then(|()| {
            // Where it is for now says nothing.
            let bad = |e: String| {
                let e = e.replace(&own.display().to_string(), url);
                format!("{} is no package of nuni: {e}", name.unwrap_or(url))
            };
            let text = crate::manifest::text(&own).map_err(|e| bad(e.0))?;
            // One for a later nuni is kept too: whoever reads it says so.
            let its_name = match crate::manifest::too_new(&text) {
                Some(package) => package.name,
                None => crate::Manifest::read(&own).map_err(|e| bad(e.0))?.name,
            };
            let found = hash::package(&own).map_err(|e| bad(e.to_string()))?;
            let place = self.place(name.unwrap_or(&its_name), rev);
            let error = |e: std::io::Error| format!("{}: {e}", place.display());
            std::fs::create_dir_all(place.parent().expect("in the store")).map_err(error)?;
            if kept(&place).is_none() {
                // What is there is damaged.
                let _ = std::fs::rename(&place, &old);
            }
            if let Err(e) = std::fs::rename(&own, &place)
                && !place.is_dir()
            {
                return Err(error(e));
            }
            std::fs::write(place.with_extension(HASH), &found).map_err(error)?;
            if kept(&place).as_ref() != Some(&found) {
                return Err(format!(
                    "the files in {} were changed and cannot be replaced: delete that directory",
                    place.display()
                ));
            }
            Ok((place, found))
        });
        clear();
        made
    }

    /// The files of commit `rev` in the directory `into`, which is made.
    fn fetch(
        &self,
        into: &Path,
        url: &str,
        rev: &str,
        version: Option<Version>,
    ) -> Result<(), String> {
        std::fs::create_dir_all(into).map_err(|e| format!("{}: {e}", into.display()))?;
        let git = |args: &[&str]| git(Some(into), args);
        git(&["init", "--quiet", "--template="])?;
        let shallow =
            |what: &str| git(&["fetch", "--quiet", "--depth=1", "--no-tags", "--", url, what]);
        // Not every server gives a commit by its name: then the tag, or all there is.
        shallow(rev)
            .or_else(|e| {
                let v = version.ok_or(e)?;
                shallow(&format!("refs/tags/{v}")).or_else(|_| shallow(&format!("refs/tags/v{v}")))
            })
            .or_else(|_| {
                let all = ["+refs/heads/*:refs/all/heads/*", "+refs/tags/*:refs/all/tags/*"];
                git(&["fetch", "--quiet", "--no-tags", "--", url, all[0], all[1]])
            })?;
        git(&["checkout", "--quiet", "--detach", rev])
            .map_err(|e| format!("{url} has no commit {rev}: {e}"))?;
        std::fs::remove_dir_all(into.join(".git")).map_err(|e| format!("{}: {e}", into.display()))
    }
}

/// The hash of a package as it was fetched is in a file beside it, with this ending.
const HASH: &str = "sha256";

/// The hash of the package at `place`, if it is all there and as it was fetched.
fn kept(place: &Path) -> Option<String> {
    let fetched = std::fs::read_to_string(place.with_extension(HASH)).ok()?;
    (hash::package(place).ok()? == fetched).then_some(fetched)
}

/// The versions that the repository at `url` has tags for, `1.2.0` or `v1.2.0`, each with the tag
/// and its commit; the newest last.
pub fn versions(url: &str) -> Result<Vec<(Version, String, String)>, String> {
    let list = git(None, &["ls-remote", "--quiet", "--tags", "--", url])?;
    let mut found: Vec<(Version, String, String)> = Vec::new();
    for (rev, name) in list.lines().filter_map(|l| l.split_once('\t')) {
        let Some(tag) = name.strip_prefix("refs/tags/") else { continue };
        // A tag with a text of its own is an object; the commit comes after it under this name.
        let (tag, peeled) = tag.strip_suffix("^{}").map_or((tag, false), |tag| (tag, true));
        let Some(v) = Version::parse(tag.strip_prefix('v').unwrap_or(tag)) else { continue };
        match found.iter_mut().find(|f| f.0 == v) {
            Some(f) if f.1 == tag && peeled => f.2 = rev.to_owned(),
            Some(f) if f.1 != tag && f.2 != rev && !peeled => {
                return Err(format!("{url} has both the tag {} and {tag}", f.1));
            }
            Some(_) => {}
            None => found.push((v, tag.to_owned(), rev.to_owned())),
        }
    }
    found.sort();
    Ok(found)
}

/// The commit the repository at `url` is at.
pub fn head(url: &str) -> Result<String, String> {
    let list = git(None, &["ls-remote", "--quiet", "--", url, "HEAD"])?;
    let rev = list.split_once('\t').map(|(rev, _)| rev.to_owned());
    rev.ok_or_else(|| format!("{url} has no commits"))
}

/// What `git` with `args` writes, in `dir`. It runs nothing of a repository's and writes its files
/// as they are.
fn git(dir: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    if let Some(dir) = dir {
        command.arg("-C").arg(dir);
    }
    for setting in [
        "core.symlinks=false",
        "core.autocrlf=false",
        "core.hooksPath=/dev/null",
        "advice.detachedHead=false",
    ] {
        command.args(["-c", setting]);
    }
    // One that runs nuni, such as a hook, would send this one to its own repository.
    for (name, _) in std::env::vars_os() {
        let own = [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_COMMON_DIR",
            "GIT_NAMESPACE",
        ];
        if own.iter().any(|n| name == *n) {
            command.env_remove(name);
        }
    }
    let out = command
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git, which packages are fetched with: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why
            .lines()
            .find(|l| l.contains("fatal:") || l.contains("error:"))
            .unwrap_or(why.trim());
        return Err(format!("git: {}", why.trim_start_matches("fatal: ")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
