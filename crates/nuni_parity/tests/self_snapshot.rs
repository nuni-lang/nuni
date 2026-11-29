//! `self-snapshot` on a scratch repository: its exit codes and output, pinned (plan E1). The
//! repository has one conformance test and no corpus; the sets that need the corpus or the
//! frozen fuzz copy cannot be judged there, which is itself a case.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&tmp);
    let (repo, cache) = (tmp.join("repo"), tmp.join("cache"));
    std::fs::create_dir_all(repo.join("tests/conformance/grammar")).unwrap();
    std::fs::create_dir_all(repo.join("parity")).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    let real = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
    std::os::unix::fs::symlink(real.canonicalize().unwrap(), repo.join("tests/prelude")).unwrap();
    std::fs::write(
        repo.join("tests/conformance/grammar/ok.elm"),
        "-- nuni-test: grammar.module.header\n-- expect: accept\nmodule Main exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "scratch"]);
    (repo, cache)
}

fn git(repo: &Path, args: &[&str]) {
    let ok = Command::new("git").args(args).current_dir(repo).status().unwrap().success();
    assert!(ok, "git {args:?}");
}

fn run(repo: &Path, cache: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni_parity"))
        .arg("self-snapshot")
        .args(args)
        .current_dir(repo)
        .env("NUNI_CACHE", cache)
        .output()
        .expect("runs");
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().expect("an exit code"), text)
}

const BASELINE: &str = "0000000000000000000000000000000000000000";

fn manifest(repo: &Path, format: &str, digests: &[(&str, &str)]) {
    manifest_with(repo, format, "none", "", digests);
}

fn manifest_with(repo: &Path, format: &str, fuzz: &str, stored: &str, digests: &[(&str, &str)]) {
    let mut text = format!(
        "format = \"{format}\"\nbaseline = \"{BASELINE}\"\nfuzz = \"{fuzz}\"\nstored = [{stored}]\n\n[digests]\n"
    );
    for (k, d) in digests {
        text.push_str(&format!("\"{k}\" = \"{d}\"\n"));
    }
    std::fs::write(repo.join("parity/snapshot.toml"), text).unwrap();
}

const FORMAT: &str = nuni_suite::snapshot::FORMAT;

#[test]
fn check_exits_0_clean_1_on_a_difference_and_2_when_it_cannot_judge() {
    let (repo, cache) = scratch("self-snapshot-check");
    let check = |args: &[&str]| run(&repo, &cache, &[&["check"], args].concat());

    // No manifest: cannot judge.
    let (code, out) = check(&["--set", "conformance"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("CANNOT JUDGE") && out.contains("self-snapshot record"), "{out}");

    // An empty baseline: the project is extra, and its current digest is shown.
    manifest(&repo, FORMAT, &[]);
    let (code, out) = check(&["--set", "conformance"]);
    assert_eq!(code, 1, "{out}");
    let line =
        out.lines().find(|l| l.starts_with("DIFFERS conformance/grammar/ok.elm")).expect(&out);
    assert!(line.ends_with("not in the baseline"), "{out}");
    let digest = line.split('(').nth(1).and_then(|r| r.split(')').next()).expect("a digest");

    // The baseline with that digest: clean.
    manifest(&repo, FORMAT, &[("conformance/grammar/ok.elm", digest)]);
    let (code, out) = check(&["--set", "conformance"]);
    assert_eq!(
        (code, out.lines().last()),
        (
            0,
            Some(
                "self-snapshot check against 0000000000000000000000000000000000000000: 0 differences, 0 cannot be judged"
            )
        ),
        "{out}"
    );

    // A changed digest, and a project the baseline has that is not recorded now.
    manifest(
        &repo,
        FORMAT,
        &[("conformance/grammar/ok.elm", "0000000000000001"), ("conformance/gone.elm", digest)],
    );
    let (code, out) = check(&["--set", "conformance"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("DIFFERS conformance/grammar/ok.elm"), "{out}");
    assert!(
        out.contains("DIFFERS conformance/gone.elm: in the baseline, not recorded now"),
        "{out}"
    );

    // Another format, a set without its inputs, a missing frozen fuzz copy: cannot judge.
    manifest(&repo, "nuni-snapshot 0", &[("conformance/grammar/ok.elm", digest)]);
    assert_eq!(check(&["--set", "conformance"]).0, 2);
    manifest(&repo, FORMAT, &[("conformance/grammar/ok.elm", digest)]);
    let (code, out) = check(&["--set", "bank"]);
    assert_eq!(code, 2, "{out}");
    let (code, out) = check(&["--set", "fuzz"]);
    assert!(code == 2 && out.contains("CANNOT JUDGE fuzz"), "{out}");
    let (code, out) = check(&["--set", "corpus"]);
    assert!(code == 2 && out.contains("corpus"), "{out}");
    assert_eq!(check(&["--set", "nope"]).0, 2);
}

#[test]
fn record_refuses_a_dirty_tree() {
    let (repo, cache) = scratch("self-snapshot-dirty");
    std::fs::write(repo.join("tests/conformance/grammar/new.elm"), "x").unwrap();
    let (code, out) = run(&repo, &cache, &["record"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("the tree is dirty") && out.contains("new.elm"), "{out}");
    // A partial record is not offered: every set or none.
    assert_eq!(run(&repo, &cache, &["record", "--set", "conformance"]).0, 2);
}

#[test]
fn a_difference_is_shown_by_module_and_entry_from_the_store() {
    let (repo, cache) = scratch("self-snapshot-store");
    // The baseline's store says `Main` was rejected; it is accepted now.
    let store = repo.join("target/self-snapshot").join(BASELINE);
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(
        store.join("conformance.modules"),
        "grammar/ok.elm\tapp/Main\t0000000000000002\n",
    )
    .unwrap();
    std::fs::write(
        store.join("conformance.entries"),
        "grammar/ok.elm\tapp/Main\tverdict\treject syntax\n",
    )
    .unwrap();
    let stored = "\"conformance\"";
    manifest_with(
        &repo,
        FORMAT,
        "none",
        stored,
        &[("conformance/grammar/ok.elm", "0000000000000001")],
    );
    let (code, out) = run(&repo, &cache, &["check", "--set", "conformance"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("DIFFERS conformance/grammar/ok.elm app/Main: differs"), "{out}");
    assert!(out.contains("    - grammar/ok.elm\tapp/Main\tverdict\treject syntax"), "{out}");
    // The current entries the store lacks (the first three, in order).
    assert!(out.contains("    + grammar/ok.elm\tapp/Main\tcst\t"), "{out}");
    // A module only the store has is a difference too.
    std::fs::write(
        store.join("conformance.modules"),
        "grammar/ok.elm\tapp/Gone\t0000000000000002\n",
    )
    .unwrap();
    let (_, out) = run(&repo, &cache, &["check", "--set", "conformance"]);
    assert!(out.contains("app/Gone: differs") && out.contains("app/Main: differs"), "{out}");
}

#[test]
fn a_frozen_fuzz_copy_that_does_not_hash_to_its_name_cannot_be_judged() {
    let (repo, cache) = scratch("self-snapshot-fuzz");
    let copy = cache.join("snapshot/fuzz/abc");
    for target in ["analyze_no_panic", "parse_roundtrip_wellformed"] {
        std::fs::create_dir_all(copy.join(target)).unwrap();
        std::fs::write(copy.join(target).join("one"), "module Main exposing (..)\n").unwrap();
    }
    manifest_with(&repo, FORMAT, "abc", "", &[]);
    let (code, out) = run(&repo, &cache, &["check", "--set", "fuzz"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("CANNOT JUDGE fuzz") && out.contains("hashes to"), "{out}");
}
