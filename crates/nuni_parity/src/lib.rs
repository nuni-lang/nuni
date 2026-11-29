//! The parity harness: everything needed to compare nuni with the official Elm compiler.
//!
//! This crate is a binary with an internal library so that its integration tests can reach
//! the modules. Nothing outside this crate may depend on it.

pub mod bank;
pub mod conformance;
pub mod corpus;
pub mod docscheck;
pub mod elmbin;
pub mod elmo;
pub mod ledger;
pub mod oracle;
pub mod phase;
pub mod record;
pub mod run;
pub mod selfsnap;
pub mod unicode;

/// Whether oracle-backed tests must run rather than skip (`NUNI_REQUIRE_ORACLE=1`).
pub fn oracle_required_env() -> bool {
    std::env::var_os("NUNI_REQUIRE_ORACLE").is_some_and(|v| v == "1")
}

/// The user's Elm home: `$ELM_HOME`, or `~/.elm`.
pub fn user_elm_home() -> Option<std::path::PathBuf> {
    std::env::var_os("ELM_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".elm")))
}

/// The directory of an installed package in the user's Elm cache
/// (`$ELM_HOME/0.19.1/packages/…`, `ELM_HOME` defaulting to `~/.elm`), if it holds
/// `artifacts.dat` and `docs.json`.
pub fn elm_package_dir(author: &str, project: &str, version: &str) -> Option<std::path::PathBuf> {
    let home = user_elm_home()?;
    let dir = home.join("0.19.1/packages").join(author).join(project).join(version);
    (dir.join("artifacts.dat").exists() && dir.join("docs.json").exists()).then_some(dir)
}

/// Shared test support: the oracle-or-skip policy and the M1 fixture list.
pub mod testing {
    use std::path::{Path, PathBuf};

    use crate::oracle::{Oracle, platform_supported, unshare_available};

    /// An oracle rooted at `root`, or `None` with a visible skip. Skipping is allowed only
    /// off Linux x86-64 and never with `NUNI_REQUIRE_ORACLE=1`; on Linux x86-64 a missing
    /// `unshare -rn` is a failure (milestone 1 plan, `oracle`).
    pub fn oracle_or_skip(root: PathBuf) -> Option<Oracle> {
        if !platform_supported() {
            assert!(
                !crate::oracle_required_env(),
                "NUNI_REQUIRE_ORACLE=1 but the oracle needs Linux x86-64"
            );
            eprintln!("SKIPPED: the elm 0.19.1 oracle needs Linux x86-64");
            return None;
        }
        assert!(
            unshare_available(),
            "`unshare -rn` must work on Linux x86-64 for the offline oracle"
        );
        Some(Oracle::new(root))
    }

    /// The included members of the fetched corpus (in the default cache, with the repository's
    /// manifest), or `None` with a visible skip; `NUNI_REQUIRE_ORACLE=1` makes a skip fail.
    pub fn corpus_members_or_skip() -> Option<Vec<crate::corpus::Member>> {
        corpus_or_skip()?.members().ok()
    }

    /// The fetched corpus, or `None` (and a SKIPPED line) without one.
    pub fn corpus_or_skip() -> Option<crate::corpus::Corpus> {
        let root = crate::oracle::default_cache_root().expect("a cache root");
        let oracle = oracle_or_skip(root)?;
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let corpus = crate::corpus::Corpus { repo, cache: oracle.root.join("corpus"), oracle };
        match corpus.members() {
            Ok(m) if !m.is_empty() && corpus.cache.join("src").exists() => Some(corpus),
            _ => {
                assert!(!crate::oracle_required_env(), "NUNI_REQUIRE_ORACLE=1 but no corpus");
                eprintln!("SKIPPED: the corpus is not fetched");
                None
            }
        }
    }

    /// The `tests/parity-fixtures/m1-*` directories under `repo`, sorted.
    pub fn m1_fixtures(repo: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(repo.join("tests/parity-fixtures"))
            .expect("fixtures dir")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("m1-")))
            .collect();
        out.sort();
        out
    }
}
