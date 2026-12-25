//! What is compiled once for a C compiler and a profile, and kept in the user's cache.

use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};

use super::{CompileError, Profile, cc};

/// The name of `what` made from `inputs` under `profile` by the C compiler there is now.
pub(super) fn name(
    what: &str,
    profile: Profile,
    inputs: impl Hash,
) -> Result<String, CompileError> {
    static VERSION: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let version = match VERSION.get() {
        Some(version) => version,
        None => {
            let output = Command::new(cc()).arg("--version").output().map_err(CompileError::Io)?;
            VERSION.get_or_init(|| output.stdout)
        }
    };
    let mut hash = DefaultHasher::new();
    (cc(), version, inputs).hash(&mut hash);
    profile.flags().for_each(|flag| flag.hash(&mut hash));
    Ok(format!("{what}-{:016x}", hash.finish()))
}

/// The directory `name` in the cache, with `file` in it and what else `make` puts there; made
/// first if this is its first use. `beside` is a place for it if there is no cache to write to.
pub(super) fn kept(
    name: &str,
    file: &str,
    beside: &Path,
    make: impl Fn(&Path) -> Result<(), CompileError>,
) -> Result<PathBuf, CompileError> {
    match cache().map(|cache| build(&cache.join(name), file, &make)) {
        Some(Err(CompileError::Io(_))) | None => build(&beside.join(name), file, &make),
        Some(result) => result,
    }
}

/// Tells a person why this build takes longer than the next.
pub(super) fn notice(what: &str) {
    if std::io::stderr().is_terminal() {
        eprintln!("nuni: compiling {what}, once");
    }
}

/// `$XDG_CACHE_HOME/nuni`, by default `~/.cache/nuni`.
pub fn cache() -> Option<PathBuf> {
    let set = |name| {
        std::env::var_os(name).filter(|value: &OsString| !value.is_empty()).map(PathBuf::from)
    };
    set("XDG_CACHE_HOME")
        .or_else(|| set("HOME").map(|home| home.join(".cache")))
        .map(|dir| dir.join("nuni"))
}

/// Makes it in a directory of this process's own, which then gets its name: nobody finds half of
/// it, and of two that build at once one wins.
fn build(
    entry: &Path,
    file: &str,
    make: &dyn Fn(&Path) -> Result<(), CompileError>,
) -> Result<PathBuf, CompileError> {
    let found = entry.join(file);
    if found.exists() {
        return Ok(entry.to_owned());
    }
    // Of this process's threads one builds and the others wait. What is built may need another
    // thing kept here, so there is a lock for each.
    static BUILDS: Mutex<Vec<(PathBuf, Arc<Mutex<()>>)>> = Mutex::new(Vec::new());
    let one = {
        let mut builds = BUILDS.lock().unwrap_or_else(PoisonError::into_inner);
        match builds.iter().find(|b| b.0 == entry) {
            Some(b) => b.1.clone(),
            None => {
                builds.push((entry.to_owned(), Arc::default()));
                builds[builds.len() - 1].1.clone()
            }
        }
    };
    let _one = one.lock().unwrap_or_else(PoisonError::into_inner);
    if found.exists() {
        return Ok(entry.to_owned());
    }
    let own = entry.with_extension(std::process::id().to_string());
    std::fs::create_dir_all(&own).map_err(CompileError::Io)?;
    let made = make(&own).and_then(|()| match std::fs::rename(&own, entry) {
        Err(e) if !found.exists() => Err(CompileError::Io(e)),
        _ => Ok(entry.to_owned()),
    });
    let _ = std::fs::remove_dir_all(&own);
    made
}
