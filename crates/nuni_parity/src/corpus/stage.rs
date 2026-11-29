//! Private, per-build `ELM_HOME`s and the shared artifact store.
//!
//! The invariant (plan M2-D1): Elm sees exactly the solved versions, and no two Elm processes
//! share a writable file. Offline Elm silently uses whatever versions are staged (its solver
//! skips unstaged ones, `Deps/Solver.hs:301-315`), so each build gets a home holding only its
//! solution: `registry.dat`, and per version a directory with `src` and `elm.json` symlinked to
//! the pristine extracted source, plus its own `artifacts.dat`.
//!
//! An `artifacts.dat` is valid for a version's direct-dependency versions, Elm's own
//! fingerprint (`Elm/Details.hs` `verifyDep`). The store keeps one per (package, version,
//! fingerprint). Files are *copied* into a home, never linked, because Elm rewrites them in
//! place; they are written back only after a build with a cacheable outcome, atomically, and
//! the first writer wins.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::registry::Version;
use crate::elmbin::PkgName;

/// A package version with the solved versions of its direct dependencies.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Staged {
    /// The package.
    pub pkg: PkgName,
    /// Its version.
    pub version: Version,
    /// Its direct dependencies' solved versions (Elm's fingerprint).
    pub fingerprint: BTreeMap<PkgName, Version>,
}

impl Staged {
    fn store_path(&self, store: &Path) -> PathBuf {
        let mut h = Sha256::new();
        for (p, v) in &self.fingerprint {
            h.update(format!("{}/{}@{v}\n", p.author, p.project).as_bytes());
        }
        let key: String = h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect();
        store
            .join(&self.pkg.author)
            .join(&self.pkg.project)
            .join(self.version.to_string())
            .join(format!("{key}.dat"))
    }
}

/// A private `ELM_HOME`, removed on drop unless [`Home::keep`] is called.
pub struct Home {
    /// The directory to pass as `ELM_HOME`.
    pub dir: PathBuf,
    staged: Vec<Staged>,
    kept: bool,
}

/// Where a version's pristine source was extracted.
pub fn source_dir(corpus: &Path, pkg: &PkgName, v: Version) -> PathBuf {
    corpus.join("src").join(&pkg.author).join(&pkg.project).join(v.to_string())
}

impl Home {
    /// Stages a home under `homes` for `solution`, with `registry_dat` as its registry.
    pub fn create(
        homes: &Path,
        corpus: &Path,
        store: &Path,
        registry_dat: &Path,
        name: &str,
        staged: Vec<Staged>,
    ) -> Result<Home, String> {
        let dir = homes.join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Home::create_in(dir, corpus, store, registry_dat, staged)
    }

    /// Stages a home in `dir`, which must not exist yet (a stage path, for a home that is
    /// published and kept: `bench`'s).
    pub fn create_in(
        dir: PathBuf,
        corpus: &Path,
        store: &Path,
        registry_dat: &Path,
        staged: Vec<Staged>,
    ) -> Result<Home, String> {
        let io = |what: &str, p: &Path| {
            let what = what.to_owned();
            let p = p.display().to_string();
            move |e: std::io::Error| format!("{what} {p}: {e}")
        };
        let packages = dir.join("0.19.1/packages");
        std::fs::create_dir_all(&packages).map_err(io("creating", &packages))?;
        std::fs::copy(registry_dat, packages.join("registry.dat"))
            .map_err(io("copying", registry_dat))?;
        let home = Home { dir, staged, kept: false };
        for s in &home.staged {
            let src = source_dir(corpus, &s.pkg, s.version);
            if !src.join("elm.json").exists() {
                return Err(format!("{} is not fetched", src.display()));
            }
            let at = packages.join(&s.pkg.author).join(&s.pkg.project).join(s.version.to_string());
            std::fs::create_dir_all(&at).map_err(io("creating", &at))?;
            for part in ["src", "elm.json"] {
                std::os::unix::fs::symlink(src.join(part), at.join(part))
                    .map_err(io("linking", &at.join(part)))?;
            }
            let stored = s.store_path(store);
            if stored.exists() {
                std::fs::copy(&stored, at.join("artifacts.dat")).map_err(io("copying", &stored))?;
            }
        }
        Ok(home)
    }

    /// Writes each staged version's `artifacts.dat` back to the store, if the store lacks it.
    /// Call only after a build with a cacheable outcome.
    pub fn write_back(&self, store: &Path) -> Result<(), String> {
        for s in &self.staged {
            let built = self
                .dir
                .join("0.19.1/packages")
                .join(&s.pkg.author)
                .join(&s.pkg.project)
                .join(s.version.to_string())
                .join("artifacts.dat");
            let dest = s.store_path(store);
            if dest.exists() || !built.exists() {
                continue;
            }
            let parent = dest.parent().expect("parent");
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            let tmp = crate::oracle::stage_path(&dest);
            std::fs::copy(&built, &tmp).map_err(|e| format!("{}: {e}", built.display()))?;
            // `hard_link` fails if `dest` exists: the first writer wins.
            let _ = std::fs::hard_link(&tmp, &dest);
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(())
    }
}

impl Home {
    /// Keeps the home on disk after this value is gone; returns its directory.
    pub fn keep(mut self) -> PathBuf {
        self.kept = true;
        self.dir.clone()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        if !self.kept {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::registry::parse_pkg;

    #[test]
    fn a_home_holds_exactly_the_staged_versions_and_writes_back_once() {
        let root = std::env::temp_dir().join(format!("nuni-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (corpus, store, homes) = (root.join("corpus"), root.join("store"), root.join("homes"));
        let pkg = parse_pkg("a/x").unwrap();
        for v in ["1.0.0", "1.1.0"] {
            let d = source_dir(&corpus, &pkg, Version::parse(v).unwrap());
            std::fs::create_dir_all(d.join("src")).unwrap();
            std::fs::write(d.join("elm.json"), "{}").unwrap();
        }
        let reg = root.join("registry.dat");
        std::fs::write(&reg, b"r").unwrap();
        let staged = || {
            vec![Staged {
                pkg: pkg.clone(),
                version: Version(1, 0, 0),
                fingerprint: BTreeMap::new(),
            }]
        };
        let home = Home::create(&homes, &corpus, &store, &reg, "t", staged()).unwrap();
        let pkgdir = home.dir.join("0.19.1/packages/a/x");
        let present: Vec<_> =
            std::fs::read_dir(&pkgdir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(present, ["1.0.0"], "the unsolved 1.1.0 is not staged");
        assert!(
            std::fs::symlink_metadata(pkgdir.join("1.0.0/src")).unwrap().file_type().is_symlink()
        );
        // Elm builds artifacts; they are written back, then a second write leaves the first.
        std::fs::write(pkgdir.join("1.0.0/artifacts.dat"), b"first").unwrap();
        home.write_back(&store).unwrap();
        std::fs::write(pkgdir.join("1.0.0/artifacts.dat"), b"second").unwrap();
        home.write_back(&store).unwrap();
        let dir = home.dir.clone();
        drop(home);
        assert!(!dir.exists(), "the home is removed");
        // A new home gets a copy (not a link) of the stored file.
        let home = Home::create(&homes, &corpus, &store, &reg, "t", staged()).unwrap();
        let a = home.dir.join("0.19.1/packages/a/x/1.0.0/artifacts.dat");
        assert_eq!(std::fs::read(&a).unwrap(), b"first");
        assert!(!std::fs::symlink_metadata(&a).unwrap().file_type().is_symlink());
        std::fs::write(&a, b"elm rewrote it").unwrap();
        let stored = staged()[0].store_path(&store);
        assert_eq!(std::fs::read(stored).unwrap(), b"first", "the store is untouched");
    }
}
