//! C libraries as objects to link (`runtime/vendor`): each is compiled once for a C compiler and a
//! profile, and kept in the user's cache.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use nuni_c::{CRYPTO_MARK, SQLITE_MARK, TLS_MARK, Uses};

use super::{CompileError, Profile, cache, run_cc};

/// One of them.
struct Library {
    name: &'static str,
    /// What a person knows it by.
    title: &'static str,
    /// What it is made of, by name. Each `.c` gives an object.
    files: &'static [(&'static str, &'static str)],
    options: &'static [&'static str],
}

/// The files of a directory of `runtime/vendor`.
macro_rules! files {
    ($dir:literal: $($name:literal),+) => {
        &[$(($name, include_str!(concat!("../../../../runtime/vendor/", $dir, "/", $name)))),+]
    };
}

/// A connection is of one thread, a text in double quotes is no string, and what no program here
/// can reach is left out.
const SQLITE: Library = Library {
    name: "sqlite",
    title: "SQLite",
    files: files!("sqlite": "sqlite3.c", "sqlite3.h"),
    options: &[
        "-DSQLITE_THREADSAFE=2",
        "-DSQLITE_DQS=0",
        "-DSQLITE_OMIT_LOAD_EXTENSION",
        "-DSQLITE_OMIT_DEPRECATED",
        "-DSQLITE_OMIT_SHARED_CACHE",
        "-DSQLITE_DEFAULT_MEMSTATUS=0",
        "-DSQLITE_DEFAULT_FOREIGN_KEYS=1",
        "-DSQLITE_ENABLE_FTS5",
    ],
};

const MONOCYPHER: Library = Library {
    name: "monocypher",
    title: "Monocypher",
    files: files!("monocypher": "monocypher.c", "monocypher.h"),
    options: &[],
};

/// What a program is compiled and linked with besides the runtime.
#[derive(Default)]
pub(super) struct Linked {
    /// Where the headers are.
    pub includes: Vec<OsString>,
    pub objects: Vec<OsString>,
}

/// The libraries `uses` needs, built first if this is their first use. `beside` is a place for them
/// if there is no cache to write to.
pub(super) fn linked(uses: Uses, profile: Profile, beside: &Path) -> Result<Linked, CompileError> {
    let mut linked = Linked::default();
    for (used, library) in [(uses.sqlite, &SQLITE), (uses.crypto, &MONOCYPHER)] {
        if used {
            let dir = built(library, profile, beside)?;
            linked.objects.extend(objects(library).map(|name| dir.join(name).into()));
            linked.includes.extend(["-I".into(), dir.into()]);
        }
    }
    if uses.tls {
        // The system's.
        linked.objects.extend(["-lssl".into(), "-lcrypto".into()]);
    }
    Ok(linked)
}

/// What a program in C starts with says which it needs.
pub(super) fn uses_of(c: &str) -> Uses {
    let marks = || c.split_inclusive('\n').take_while(|line| line.starts_with("#define "));
    Uses {
        sqlite: marks().any(|line| line == SQLITE_MARK),
        crypto: marks().any(|line| line == CRYPTO_MARK),
        tls: marks().any(|line| line == TLS_MARK),
        ..Uses::default()
    }
}

/// The names of its objects.
fn objects(library: &Library) -> impl Iterator<Item = String> {
    library.files.iter().filter_map(|(name, _)| Some(format!("{}.o", name.strip_suffix(".c")?)))
}

/// The directory with its headers and objects.
fn built(library: &Library, profile: Profile, beside: &Path) -> Result<PathBuf, CompileError> {
    // A development build is not about the library: it takes the same as others.
    let profile = if profile == Profile::Development { Profile::Normal } else { profile };
    let name = cache::name(library.name, profile, (library.files, library.options))?;
    let last = objects(library).last().expect("a source");
    cache::kept(&name, &last, beside, |dir| {
        cache::notice(library.title);
        for (name, text) in library.files {
            std::fs::write(dir.join(name), text).map_err(CompileError::Io)?;
        }
        for object in objects(library) {
            let source = dir.join(&object).with_extension("c");
            let mut args: Vec<OsString> = library.options.iter().map(OsString::from).collect();
            args.extend([
                "-w".into(),
                "-c".into(),
                "-o".into(),
                dir.join(&object).into(),
                source.clone().into(),
            ]);
            run_cc(profile, &args)?;
            std::fs::remove_file(&source).map_err(CompileError::Io)?;
        }
        Ok(())
    })
}
