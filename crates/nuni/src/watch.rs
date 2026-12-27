//! `--watch`: the command again each time a source changes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::time::{Duration, Instant, SystemTime};

use nuni_project::{lock, manifest, neighbours};

use super::{Output, dotenv, project_at};

/// How often the files are looked at.
const EVERY: Duration = Duration::from_millis(150);

/// How long a program has to end once told to: longer than a server takes to answer what it has begun.
const PATIENCE: Duration = Duration::from_secs(12);

/// Runs `nuni` with `args`, and again after each change, until stopped. A program still running
/// is told to end first.
pub(super) fn command(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let nuni = std::env::current_exe().map_err(|e| format!("--watch: {e}"))?;
    let file = args.iter().skip(1).map(Path::new).find(|p| p.exists());
    let place = file.unwrap_or(Path::new("."));
    let root = project_at(place).map_err(|e| e.to_string())?.unwrap_or_else(|| place.to_owned());
    let mut seen = sources(&root);
    loop {
        let mut child =
            Command::new(&nuni).args(args).spawn().map_err(|e| format!("--watch: {e}"))?;
        loop {
            std::thread::sleep(EVERY);
            // Reaps it, if it has ended.
            let _ = child.try_wait();
            let now = sources(&root);
            if now != seen {
                seen = now;
                break;
            }
        }
        end(&mut child)?;
        errln!(o, "\n-- {} --\n", args.join(" "));
    }
}

/// The sources at `root` and in it, and in the directories it depends on, each with when it was written and its size.
fn sources(root: &Path) -> BTreeMap<PathBuf, (Option<SystemTime>, u64)> {
    let mut found = BTreeMap::new();
    let mut left = neighbours(root);
    left.extend([root.to_owned(), root.join(dotenv::FILE)]);
    while let Some(path) = left.pop() {
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.is_dir() {
            let entries = std::fs::read_dir(&path).into_iter().flatten().flatten();
            left.extend(
                entries
                    .filter(|e| !e.file_name().as_encoded_bytes().starts_with(b"."))
                    .filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink()))
                    .map(|e| e.path()),
            );
        } else if path.extension().is_some_and(|e| e == "nuni")
            || (path.file_name())
                .is_some_and(|n| n == manifest::FILE || n == lock::FILE || n == dotenv::FILE)
        {
            found.insert(path, (meta.modified().ok(), meta.len()));
        }
    }
    found
}

/// Tells `child` to end, and makes it if it does not.
fn end(child: &mut Child) -> Result<(), String> {
    let ended = |child: &mut Child| child.try_wait().map_err(|e| format!("--watch: {e}"));
    if ended(child)?.is_some() {
        return Ok(());
    }
    let _ = Command::new("kill").arg(child.id().to_string()).status();
    let told = Instant::now();
    while ended(child)?.is_none() {
        if told.elapsed() > PATIENCE {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}
