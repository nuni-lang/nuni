//! Development builds: a program's parts compiled side by side, and each object kept while its
//! part stays the same.

use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use elmx_c::{HEADER, Parts, Uses, split_runtime};

use super::{CompileError, Profile, cache, link, run_cc, sqlite};

/// How long the object of a part that no build uses is kept: an edit undone finds it.
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

/// Compiles `parts` to binary `out`, keeping objects in directory `objects`, at most `jobs` at a
/// time.
pub fn compile_parts(
    parts: &Parts,
    objects: &Path,
    out: &Path,
    profile: Profile,
    jobs: usize,
) -> Result<(), CompileError> {
    std::fs::create_dir_all(objects).map_err(CompileError::Io)?;
    let sqlite = parts.uses.sqlite.then(|| sqlite::built(profile, objects)).transpose()?;
    let runtime = runtime(parts.uses, sqlite.as_deref(), profile, objects)?;
    // The largest first, so that none is left for the end.
    let mut order: Vec<usize> = (0..parts.units.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(parts.units[i].len()));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut made = Vec::new();
        while let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            made.push((i, object(&parts.units[i], &runtime, sqlite.as_deref(), objects, profile)?));
        }
        Ok::<_, CompileError>(made)
    };
    let mut made = std::thread::scope(|scope| {
        let workers: Vec<_> =
            (0..jobs.clamp(1, order.len().max(1))).map(|_| scope.spawn(work)).collect();
        let mut made = Vec::new();
        for worker in workers {
            made.extend(worker.join().expect("a worker")?);
        }
        Ok::<_, CompileError>(made)
    })?;
    made.sort();
    let mut all: Vec<OsString> = made.into_iter().map(|(_, path)| path.into()).collect();
    all.push(runtime.join("runtime.o").into());
    all.extend(sqlite.map(|dir| dir.join("sqlite3.o").into()));
    link(profile, &all, out)?;
    prune(objects);
    Ok(())
}

/// The directory of the runtime's object and header, built first if this is its first use.
fn runtime(
    uses: Uses,
    sqlite: Option<&Path>,
    profile: Profile,
    beside: &Path,
) -> Result<PathBuf, CompileError> {
    let runtime = split_runtime(uses);
    let name = cache::name("runtime", profile, (&runtime.source, &runtime.header))?;
    cache::kept(&name, "runtime.o", beside, |dir| {
        cache::notice("the runtime");
        let source = dir.join("runtime.c");
        std::fs::write(&source, &runtime.source).map_err(CompileError::Io)?;
        std::fs::write(dir.join(HEADER), &runtime.header).map_err(CompileError::Io)?;
        let mut args: Vec<OsString> = vec!["-w".into(), "-c".into()];
        if let Some(sqlite) = sqlite {
            args.extend(["-I".into(), sqlite.into()]);
        }
        // Once, so it can as well be fast.
        if profile == Profile::Development {
            args.push("-O2".into());
        }
        args.extend(["-o".into(), dir.join("runtime.o").into(), source.into()]);
        run_cc(profile, &args)
    })
}

/// The object of `unit`, compiled if it is not in `objects`.
fn object(
    unit: &str,
    runtime: &Path,
    sqlite: Option<&Path>,
    objects: &Path,
    profile: Profile,
) -> Result<PathBuf, CompileError> {
    // The runtime's directory names the compiler, its flags and the header.
    let hash = |salt: u8| {
        let mut hash = DefaultHasher::new();
        (salt, runtime.file_name(), unit).hash(&mut hash);
        hash.finish()
    };
    let name = format!("{:016x}{:016x}", hash(0), hash(1));
    let object = objects.join(format!("{name}.o"));
    if let Ok(file) = std::fs::File::open(&object) {
        // Used now. If that cannot be noted it is compiled again some day.
        let _ = file.set_modified(SystemTime::now());
        return Ok(object);
    }
    // A file of this call's own: others may compile the same part now.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let (process, call) = (std::process::id(), CALLS.fetch_add(1, Ordering::Relaxed));
    let own = |end: &str| objects.join(format!("{name}.{process}-{call}.{end}"));
    let (source, made) = (own("c"), own("o"));
    let compile = || {
        std::fs::write(&source, unit).map_err(CompileError::Io)?;
        let mut args: Vec<OsString> = vec!["-I".into(), runtime.into()];
        if let Some(sqlite) = sqlite {
            args.extend(["-I".into(), sqlite.into()]);
        }
        args.extend(["-c".into(), "-o".into(), (&made).into(), (&source).into()]);
        run_cc(profile, &args)?;
        std::fs::rename(&made, &object).map_err(CompileError::Io)
    };
    let result = compile();
    let _ = std::fs::remove_file(&source);
    if result.is_err() {
        let _ = std::fs::remove_file(&made);
    }
    result.map(|()| object)
}

/// Removes the objects no build has used lately, and what a killed build left.
fn prune(objects: &Path) {
    for entry in std::fs::read_dir(objects).into_iter().flatten().flatten() {
        let used = entry.metadata().and_then(|m| m.modified()).ok();
        if used.and_then(|used| used.elapsed().ok()).is_some_and(|age| age > KEPT) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
