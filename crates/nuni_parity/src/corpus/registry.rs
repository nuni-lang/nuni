//! The package registry: the `/all-packages` snapshot and Elm's `registry.dat`.
//!
//! `registry.dat` is `Deps.Registry.Registry` in `Data.Binary` form (elm 0.19.1,
//! `builder/src/Deps/Registry.hs`): a total version count, then a `Map Pkg.Name KnownVersions`.
//! `Int`s are 8-byte big-endian, a map is its size then its ascending entries, a list is its
//! length then its elements, a name is two length-prefixed (one byte) UTF-8 strings, and a
//! version is three bytes (or 255 and three big-endian `Word16`s when a part exceeds 254).

use std::collections::BTreeMap;
use std::fmt;

use crate::elmbin::PkgName;

/// A package version `major.minor.patch`, ordered as Elm orders them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Version(pub u16, pub u16, pub u16);

impl Version {
    /// Parses `1.0.5`.
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = s.split('.').map(|p| p.parse::<u16>().ok());
        let v = Version(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(v)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Parses `author/project`.
pub fn parse_pkg(s: &str) -> Option<PkgName> {
    let (author, project) = s.split_once('/')?;
    (!author.is_empty() && !project.is_empty() && !project.contains('/'))
        .then(|| PkgName { author: author.to_owned(), project: project.to_owned() })
}

/// Every published version of every package, newest first.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Registry {
    /// Versions per package, newest first.
    pub versions: BTreeMap<PkgName, Vec<Version>>,
}

impl Registry {
    /// Reads the `/all-packages` JSON (`{"author/project": ["1.0.0", …], …}`).
    pub fn from_all_packages(json: &[u8]) -> Result<Registry, String> {
        let map: BTreeMap<String, Vec<String>> =
            serde_json::from_slice(json).map_err(|e| format!("all-packages: {e}"))?;
        let mut versions = BTreeMap::new();
        for (name, vs) in map {
            let pkg = parse_pkg(&name).ok_or_else(|| format!("bad package name {name:?}"))?;
            let mut parsed = vs
                .iter()
                .map(|v| Version::parse(v).ok_or_else(|| format!("{name}: bad version {v:?}")))
                .collect::<Result<Vec<_>, _>>()?;
            if parsed.is_empty() {
                return Err(format!("{name}: no versions"));
            }
            // Elm sorts newest first (`allPkgsDecoder`).
            parsed.sort_by(|a, b| b.cmp(a));
            parsed.dedup();
            versions.insert(pkg, parsed);
        }
        Ok(Registry { versions })
    }

    /// The versions of `pkg`, newest first.
    pub fn get(&self, pkg: &PkgName) -> &[Version] {
        self.versions.get(pkg).map_or(&[], Vec::as_slice)
    }

    /// The total number of versions (Elm's `_count`).
    pub fn count(&self) -> usize {
        self.versions.values().map(Vec::len).sum()
    }

    /// Encodes as Elm's `registry.dat`.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        put_int(&mut out, self.count());
        put_int(&mut out, self.versions.len());
        // `BTreeMap` order is `(author, project)` by bytes, Elm's `Map.toAscList` order.
        for (pkg, vs) in &self.versions {
            put_name(&mut out, &pkg.author);
            put_name(&mut out, &pkg.project);
            put_version(&mut out, vs[0]);
            put_int(&mut out, vs.len() - 1);
            for &v in &vs[1..] {
                put_version(&mut out, v);
            }
        }
        out
    }

    /// Decodes Elm's `registry.dat`.
    pub fn decode(bytes: &[u8]) -> Result<Registry, String> {
        let mut r = Reader { bytes, at: 0 };
        let count = r.int()?;
        let n = r.int()?;
        let mut versions = BTreeMap::new();
        for _ in 0..n {
            let pkg = PkgName { author: r.name()?, project: r.name()? };
            let newest = r.version()?;
            let m = r.int()?;
            let mut vs = vec![newest];
            for _ in 0..m {
                vs.push(r.version()?);
            }
            versions.insert(pkg, vs);
        }
        if r.at != bytes.len() {
            return Err(format!("{} trailing bytes", bytes.len() - r.at));
        }
        let reg = Registry { versions };
        if reg.count() != count {
            return Err(format!("count {count} but {} versions", reg.count()));
        }
        Ok(reg)
    }
}

fn put_int(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice(&(n as i64).to_be_bytes());
}

fn put_name(out: &mut Vec<u8>, s: &str) {
    assert!(s.len() < 256, "package name part over 255 bytes: {s}");
    out.push(s.len() as u8);
    out.extend_from_slice(s.as_bytes());
}

fn put_version(out: &mut Vec<u8>, Version(a, b, c): Version) {
    if a < 255 && b < 256 && c < 256 {
        out.extend_from_slice(&[a as u8, b as u8, c as u8]);
    } else {
        out.push(255);
        for part in [a, b, c] {
            out.extend_from_slice(&part.to_be_bytes());
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or_else(|| format!("truncated at byte {}", self.at))?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn int(&mut self) -> Result<usize, String> {
        let v = i64::from_be_bytes(self.take(8)?.try_into().expect("8 bytes"));
        usize::try_from(v).map_err(|_| format!("negative count {v}"))
    }

    fn name(&mut self) -> Result<String, String> {
        let n = self.take(1)?[0] as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "non-UTF-8 name".to_owned())
    }

    fn version(&mut self) -> Result<Version, String> {
        let first = self.take(1)?[0];
        if first == 255 {
            let w = |r: &mut Self| -> Result<u16, String> {
                Ok(u16::from_be_bytes(r.take(2)?.try_into().expect("2 bytes")))
            };
            Ok(Version(w(self)?, w(self)?, w(self)?))
        } else {
            let rest = self.take(2)?;
            Ok(Version(first as u16, rest[0] as u16, rest[1] as u16))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(Version::parse("1.0.5"), Some(Version(1, 0, 5)));
        assert_eq!(Version::parse("1.0"), None);
        assert_eq!(Version::parse("1.0.5.1"), None);
        assert!(Version(1, 10, 0) > Version(1, 9, 9));
    }

    #[test]
    fn all_packages_sorts_newest_first() {
        let r = Registry::from_all_packages(br#"{"elm/core":["1.0.0","1.0.5","1.0.2"]}"#).unwrap();
        let core = parse_pkg("elm/core").unwrap();
        assert_eq!(r.get(&core), [Version(1, 0, 5), Version(1, 0, 2), Version(1, 0, 0)]);
        assert_eq!(r.count(), 3);
    }

    #[test]
    fn encode_decode_round_trip_with_wide_versions() {
        let r = Registry::from_all_packages(
            br#"{"b/x":["300.0.1","1.2.3"],"a/z":["0.0.1"],"a/y":["2.0.0","1.0.0"]}"#,
        )
        .unwrap();
        assert_eq!(Registry::decode(&r.encode()).unwrap(), r);
    }

    /// The independent oracle: Elm's own `registry.dat`, re-encoded byte for byte.
    #[test]
    fn elm_s_own_registry_dat_reencodes_identically() {
        let Some(home) = crate::user_elm_home() else { return };
        let Ok(bytes) = std::fs::read(home.join("0.19.1/packages/registry.dat")) else {
            eprintln!("SKIPPED: no registry.dat");
            return;
        };
        let r = Registry::decode(&bytes).expect("decodes");
        assert!(r.count() > 1000);
        assert_eq!(r.encode(), bytes);
    }
}
