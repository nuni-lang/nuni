//! Downloads from package.elm-lang.org and GitHub, and safe zip extraction.
//!
//! Requests send a generic User-Agent and nothing about the user. Package metadata (`elm.json`
//! per version, `endpoint.json`) is cached forever under `$NUNI_CACHE/corpus/meta/`: a published
//! version never changes. Zipballs are verified against the SHA-1 that `endpoint.json` gives.

use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use sha1::{Digest, Sha1};

use super::registry::Version;
use crate::elmbin::PkgName;

const SITE: &str = "https://package.elm-lang.org";
const USER_AGENT: &str = "nuni-parity";

/// `GET url` with retries and backoff. 404 is not retried.
pub fn get(url: &str) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for attempt in 0..4u32 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(1 << attempt));
        }
        let result = ureq::get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept-Encoding", "gzip")
            .call();
        match result {
            Ok(resp) => {
                let mut body = Vec::new();
                match resp.into_body().into_reader().read_to_end(&mut body) {
                    Ok(_) => return Ok(body),
                    Err(e) => last = format!("{url}: {e}"),
                }
            }
            Err(ureq::Error::StatusCode(404)) => return Err(format!("{url}: 404")),
            Err(e) => last = format!("{url}: {e}"),
        }
    }
    Err(last)
}

/// Package metadata, fetched once and cached.
pub struct Meta {
    /// `$NUNI_CACHE/corpus/meta`.
    pub root: PathBuf,
}

impl Meta {
    fn cached(&self, rel: &str, url: &str) -> Result<Vec<u8>, String> {
        let path = self.root.join(rel);
        if let Ok(bytes) = std::fs::read(&path) {
            return Ok(bytes);
        }
        let bytes = get(url)?;
        write_atomic(&path, &bytes)?;
        Ok(bytes)
    }

    /// A version's `elm.json`, as published.
    pub fn elm_json_bytes(&self, pkg: &PkgName, v: Version) -> Result<Vec<u8>, String> {
        let (a, p) = (&pkg.author, &pkg.project);
        self.cached(
            &format!("{a}/{p}/{v}/elm.json"),
            &format!("{SITE}/packages/{a}/{p}/{v}/elm.json"),
        )
    }

    /// A version's `elm.json`.
    pub fn elm_json(&self, pkg: &PkgName, v: Version) -> Result<serde_json::Value, String> {
        let (a, p) = (&pkg.author, &pkg.project);
        let bytes = self.cached(
            &format!("{a}/{p}/{v}/elm.json"),
            &format!("{SITE}/packages/{a}/{p}/{v}/elm.json"),
        )?;
        serde_json::from_slice(&bytes).map_err(|e| format!("{a}/{p}@{v} elm.json: {e}"))
    }

    /// A version's zipball URL and SHA-1 (`endpoint.json`).
    pub fn endpoint(&self, pkg: &PkgName, v: Version) -> Result<(String, String), String> {
        let (a, p) = (&pkg.author, &pkg.project);
        let bytes = self.cached(
            &format!("{a}/{p}/{v}/endpoint.json"),
            &format!("{SITE}/packages/{a}/{p}/{v}/endpoint.json"),
        )?;
        let e: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{a}/{p}@{v} endpoint: {e}"))?;
        match (e["url"].as_str(), e["hash"].as_str()) {
            (Some(u), Some(h)) => Ok((u.to_owned(), h.to_owned())),
            _ => Err(format!("{a}/{p}@{v}: endpoint.json lacks url or hash")),
        }
    }
}

/// The SHA-1 of `bytes`, lowercase hex.
pub fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Writes `bytes` to `path` via a temporary file and rename, creating parents.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().expect("a parent");
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Unique per write: threads of one process may write the same path at once.
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!(
        ".{}.tmp-{}-{n}",
        path.file_name().expect("a name").to_string_lossy(),
        std::process::id()
    ));
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Why an archive was refused: an absolute path, a `..` component, or anything but plain
/// names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unsafe(pub String);

/// Extracts a GitHub zipball into `dest` as Elm 0.19.1 does (`builder/src/File.hs`
/// `writePackage`): strip the top folder, keep only `src/…`, `LICENSE`, `README.md` and
/// `elm.json`, and write every entry as a regular file (a symlink entry becomes a file holding
/// its target, as in Elm, so no link is ever created). Absolute paths and `..` are refused.
/// `dest` appears only when complete.
pub fn extract_zip(zip: &[u8], dest: &Path) -> Result<(), String> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| format!("zip: {e}"))?;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let staged = dest.with_extension(format!("stage-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staged);
    let result = (|| -> Result<(), String> {
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("zip entry {i}: {e}"))?;
            let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
            let rel =
                safe_relative(&name).map_err(|u| format!("refusing unsafe archive: {u:?}"))?;
            let Some(rel) = rel else { continue };
            let kept = rel.starts_with("src")
                || ["LICENSE", "README.md", "elm.json"].iter().any(|f| rel == Path::new(f));
            if !kept {
                continue;
            }
            let out = staged.join(&rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                continue;
            }
            std::fs::create_dir_all(out.parent().expect("parent")).map_err(|e| e.to_string())?;
            let mut bytes = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut bytes).map_err(|e| format!("{name}: {e}"))?;
            std::fs::write(&out, bytes).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(e);
    }
    std::fs::create_dir_all(dest.parent().expect("parent")).map_err(|e| e.to_string())?;
    match std::fs::rename(&staged, dest) {
        Ok(()) => Ok(()),
        // Another fetcher finished first; its copy is identical.
        Err(_) if dest.exists() => {
            let _ = std::fs::remove_dir_all(&staged);
            Ok(())
        }
        Err(e) => Err(format!("{}: {e}", dest.display())),
    }
}

/// The path of an archive entry below the stripped top folder: `None` for the top folder
/// itself, an error for anything unsafe.
pub fn safe_relative(name: &str) -> Result<Option<PathBuf>, Unsafe> {
    let path = Path::new(name);
    let mut parts = Vec::new();
    for c in path.components() {
        match c {
            Component::Normal(p) => parts.push(p),
            _ => return Err(Unsafe(name.to_owned())),
        }
    }
    if name.starts_with('/') || name.contains('\\') {
        return Err(Unsafe(name.to_owned()));
    }
    let rel: PathBuf = parts.iter().skip(1).collect();
    Ok((!rel.as_os_str().is_empty()).then_some(rel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_entries_are_refused() {
        assert!(safe_relative("top/../../etc/passwd").is_err());
        assert!(safe_relative("/etc/passwd").is_err());
        assert!(safe_relative("top\\..\\x").is_err());
        // `.` components are dropped by normalisation, so `top/./x` is just `x`.
        assert_eq!(safe_relative("top/./x"), Ok(Some("x".into())));
        assert_eq!(safe_relative("top/"), Ok(None));
        assert_eq!(safe_relative("top/src/A.elm"), Ok(Some("src/A.elm".into())));
    }

    fn zip_of(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes, mode) in entries {
            let mut o = zip::write::SimpleFileOptions::default();
            if let Some(m) = mode {
                o = o.unix_permissions(*m);
            }
            w.start_file(*name, o).unwrap();
            w.write_all(bytes).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn extraction_keeps_what_elm_keeps_and_refuses_traversal() {
        let root = std::env::temp_dir().join(format!("nuni-extract-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ok = zip_of(&[
            ("p-1/elm.json", b"{}", None),
            ("p-1/src/A.elm", b"x", None),
            ("p-1/tests/T.elm", b"t", None),
            // A symlink entry: Elm writes its stored target as a regular file.
            ("p-1/src/Link.elm", b"A.elm", Some(0o120777)),
        ]);
        extract_zip(&ok, &root.join("ok")).unwrap();
        assert_eq!(std::fs::read(root.join("ok/src/A.elm")).unwrap(), b"x");
        assert!(!root.join("ok/tests").exists(), "Elm keeps only src/, elm.json, LICENSE, README");
        let link = root.join("ok/src/Link.elm");
        assert!(!std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read(&link).unwrap(), b"A.elm");
        let bad = zip_of(&[("p-1/elm.json", b"{}", None), ("p-1/../../escape", b"x", None)]);
        assert!(extract_zip(&bad, &root.join("bad")).is_err());
        assert!(!root.join("bad").exists(), "nothing appears on refusal");
        assert!(!root.join("escape").exists() && !root.parent().unwrap().join("escape").exists());
    }

    #[test]
    fn sha1_matches_a_known_digest() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
