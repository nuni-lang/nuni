//! `negative check` on a scratch repository: its output and exit codes, pinned.
//!
//! The suite here is two conformance tests and no elm-format files or mutants (those need the
//! fetched corpus; `negative check` on the real suite runs them, and the mutation operators
//! have unit tests). Needs the oracle (see `oracle_runner.rs`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(name: &str) -> Option<(PathBuf, PathBuf)> {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let cache = tmp.join("cache");
    nuni_parity::testing::oracle_or_skip(cache.clone())?;
    let repo = tmp.join("repo");
    let tests = repo.join("tests/conformance/grammar");
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::create_dir_all(repo.join("parity")).unwrap();
    // The tests load against the repository's prelude.
    let prelude = repo.join("tests/prelude");
    if !prelude.exists() {
        let real = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
        std::os::unix::fs::symlink(real.canonicalize().unwrap(), &prelude).unwrap();
    }
    std::fs::write(
        tests.join("ok.elm"),
        "-- nuni-test: grammar.module.header\n-- expect: accept\nmodule Main exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    std::fs::write(
        tests.join("bad.elm"),
        "-- nuni-test: grammar.module.header\n-- expect: reject syntax\nmodule Main exposing (..)\n\n\nx =\n    (\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("parity/negative.toml"),
        "# no elm-format files, no mutants\nmutants = [\n]\n",
    )
    .unwrap();
    // No mutants, all pinned.
    std::fs::write(repo.join("parity/mutants.toml"), "# none\n").unwrap();
    Some((repo, cache))
}

fn negative_check(repo: &Path, cache: &Path, args: &[&str], inject: Option<&str>) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nuni_parity"));
    cmd.args(["negative", "check"]).args(args).current_dir(repo).env("NUNI_CACHE", cache);
    match inject {
        Some(m) => cmd.env("NUNI_PARITY_INJECT_INTERNAL", m),
        None => cmd.env_remove("NUNI_PARITY_INJECT_INTERNAL"),
    };
    let out = cmd.output().expect("run nuni_parity");
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().expect("an exit code"), text)
}

const TAIL: &str = "  elm-format: 0 cases, 0 modules match, 0 mismatches, 0 internal errors, 0 not compared\n\
                    \x20 conformance: 2 cases, 2 modules match, 0 mismatches, 0 internal errors, 0 not compared\n\
                    \x20 mutants: 0 cases, 0 modules match, 0 mismatches, 0 internal errors, 0 not compared\n\
                    \x20 first errors as Elm's: syntax 0/1\n\
                    \x20 sanity: the oracle rejects 0 of 0 mutants at Syntax (0.0%; at least 15% needed)\n\
                    \x20 sanity (names): the oracle rejects 0 of 0 mutants at Imports or Names (0.0%; at least 15% needed)\n\
                    \x20 sanity (types): the oracle rejects 0 of 0 mutants at Types (0.0%; at least 15% needed)\n\
                    \x20 sanity (patterns): the oracle rejects 0 of 0 mutants at Patterns (0.0%; at least 15% needed)\n";

#[test]
fn a_matching_suite_exits_0() {
    let Some((repo, cache)) = repo("negative-match") else { return };
    let (code, out) = negative_check(&repo, &cache, &[], None);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            format!("negative check through {}: 0 mismatches, 0 internal errors, 0 not compared, 0 unjudged, 0 ledger firings\n{TAIL}", nuni_suite::runner::CHECKED_THROUGH.as_str()).as_str()
        )
    );
    // `--spec` reads another manifest of the same form (mutation fuzzing's fresh seeds).
    std::fs::rename(repo.join("parity/negative.toml"), repo.join("other.toml")).unwrap();
    let (code, out) = negative_check(&repo, &cache, &["--spec", "other.toml", "--jobs", "1"], None);
    assert_eq!(code, 0, "{out}");
    std::fs::rename(repo.join("other.toml"), repo.join("parity/negative.toml")).unwrap();
}

#[test]
fn an_internal_error_fails_the_run_and_bad_arguments_exit_2() {
    let Some((repo, cache)) = repo("negative-internal") else { return };
    let (code, out) = negative_check(&repo, &cache, &[], Some("Main"));
    assert_eq!(code, 1, "{out}");
    assert_eq!(out.matches("nuni internal error (after syntax)").count(), 2, "{out}");
    assert!(out.starts_with("INTERNAL grammar/"), "{out}");
    assert_eq!(negative_check(&repo, &cache, &["--jobs", "x"], None).0, 2);
    // The committed suite's mutants must be pinned: without the manifest the run stops; another
    // spec (fresh seeds) is not pinned.
    std::fs::rename(repo.join("parity/mutants.toml"), repo.join("pins.toml")).unwrap();
    let (code, out) = negative_check(&repo, &cache, &[], None);
    assert!(
        code == 2 && out.contains("parity/mutants.toml") && out.contains("--record-mutants"),
        "{out}"
    );
    let (code, out) = negative_check(&repo, &cache, &["--spec", "parity/negative.toml"], None);
    assert_eq!(code, 0, "{out}");
    // A pin the suite no longer generates stops it too.
    std::fs::write(repo.join("parity/mutants.toml"), "x-1-0 = 00\n").unwrap();
    let (code, out) = negative_check(&repo, &cache, &[], None);
    assert!(code == 2 && out.contains("x-1-0 is pinned but no longer generated"), "{out}");
    std::fs::rename(repo.join("pins.toml"), repo.join("parity/mutants.toml")).unwrap();
    std::fs::remove_file(repo.join("parity/negative.toml")).unwrap();
    let (code, out) = negative_check(&repo, &cache, &[], None);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("parity/negative.toml"), "{out}");
}
