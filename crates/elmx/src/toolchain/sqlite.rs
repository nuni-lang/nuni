//! SQLite as an object to link: compiled once for a C compiler and a profile, and kept in the
//! user's cache.

use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{CompileError, Profile, cc, run_cc};

const SOURCE: &str = include_str!("../../../../runtime/vendor/sqlite/sqlite3.c");
const HEADER: &str = include_str!("../../../../runtime/vendor/sqlite/sqlite3.h");

/// How it is built: a connection is of one thread, a text in double quotes is no string, and
/// what no program here can reach is left out.
const OPTIONS: [&str; 8] = [
    "-DSQLITE_THREADSAFE=2",
    "-DSQLITE_DQS=0",
    "-DSQLITE_OMIT_LOAD_EXTENSION",
    "-DSQLITE_OMIT_DEPRECATED",
    "-DSQLITE_OMIT_SHARED_CACHE",
    "-DSQLITE_DEFAULT_MEMSTATUS=0",
    "-DSQLITE_DEFAULT_FOREIGN_KEYS=1",
    "-DSQLITE_ENABLE_FTS5",
];

/// The object's directory, with its header; built first if this is its first use. `beside` is a
/// place for it if there is no cache to write to.
pub(super) fn built(profile: Profile, beside: &Path) -> Result<PathBuf, CompileError> {
    let version = Command::new(cc()).arg("--version").output().map_err(CompileError::Io)?;
    let mut hash = DefaultHasher::new();
    (cc(), version.stdout, SOURCE, OPTIONS).hash(&mut hash);
    profile.flags().for_each(|flag| flag.hash(&mut hash));
    let name = format!("sqlite-{:016x}", hash.finish());
    match cache().map(|cache| build(&cache.join(&name), profile)) {
        Some(Err(CompileError::Io(_))) | None => build(&beside.join(&name), profile),
        Some(result) => result,
    }
}

/// `$XDG_CACHE_HOME/elmx`, by default `~/.cache/elmx`.
fn cache() -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|value: &OsString| !value.is_empty()).map(PathBuf::from);
    set("XDG_CACHE_HOME").or_else(|| set("HOME").map(|home| home.join(".cache"))).map(|dir| dir.join("elmx"))
}

/// Builds it in a directory of this process's own, which then gets its name: nobody finds half of
/// it, and of two that build at once one wins.
fn build(entry: &Path, profile: Profile) -> Result<PathBuf, CompileError> {
    let object = entry.join("sqlite3.o");
    if object.exists() {
        return Ok(entry.to_owned());
    }
    static BUILDS: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = BUILDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if object.exists() {
        return Ok(entry.to_owned());
    }
    let own = entry.with_extension(std::process::id().to_string());
    std::fs::create_dir_all(&own).map_err(CompileError::Io)?;
    let compile = || {
        eprintln!("elmx: compiling SQLite, once");
        let source = own.join("sqlite3.c");
        std::fs::write(&source, SOURCE).map_err(CompileError::Io)?;
        std::fs::write(own.join("sqlite3.h"), HEADER).map_err(CompileError::Io)?;
        let mut args: Vec<OsString> = OPTIONS.iter().map(OsString::from).collect();
        args.extend(["-w".into(), "-c".into(), "-o".into(), own.join("sqlite3.o").into(), source.clone().into()]);
        run_cc(profile, &args)?;
        std::fs::remove_file(&source).map_err(CompileError::Io)?;
        match std::fs::rename(&own, entry) {
            Err(e) if !object.exists() => Err(CompileError::Io(e)),
            _ => Ok(entry.to_owned()),
        }
    };
    let result = compile();
    let _ = std::fs::remove_dir_all(&own);
    result
}
