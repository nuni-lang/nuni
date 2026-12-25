//! SQLite as an object to link: compiled once for a C compiler and a profile, and kept in the
//! user's cache.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{CompileError, Profile, cache, run_cc};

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
    // A development build is not about SQLite: it takes the same as others.
    let profile = if profile == Profile::Development { Profile::Normal } else { profile };
    let name = cache::name("sqlite", profile, (SOURCE, OPTIONS))?;
    cache::kept(&name, "sqlite3.o", beside, |dir| {
        cache::notice("SQLite");
        let source = dir.join("sqlite3.c");
        std::fs::write(&source, SOURCE).map_err(CompileError::Io)?;
        std::fs::write(dir.join("sqlite3.h"), HEADER).map_err(CompileError::Io)?;
        let mut args: Vec<OsString> = OPTIONS.iter().map(OsString::from).collect();
        let object = dir.join("sqlite3.o");
        args.extend(["-w".into(), "-c".into(), "-o".into(), object.into(), source.clone().into()]);
        run_cc(profile, &args)?;
        std::fs::remove_file(&source).map_err(CompileError::Io)
    })
}
