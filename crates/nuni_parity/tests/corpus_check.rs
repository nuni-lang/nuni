//! `corpus check` on a one-member fixture corpus: its output and exit codes, pinned.
//!
//! The fixture is an application with an accepted module and a syntax error, built by the
//! oracle into a scratch cache under the cache key `corpus build` would use; the command then
//! finds that build, as it finds the real corpus's. `Bad`'s first error is reported at a
//! different position by the two sides (a metric, counted in the summary). Needs the oracle (see `oracle_runner.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use nuni_parity::corpus::manifest::{Entry, Manifest};
use nuni_parity::corpus::{key_extra, module_paths};
use nuni_parity::oracle::{RunSpec, Variant};
use nuni_suite::header::TEST_ELM_JSON;

/// The scratch cache and repository, with the fixture built; `None` when the oracle is skipped.
fn fixture(name: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let cache = tmp.join("cache");
    let oracle = nuni_parity::testing::oracle_or_skip(cache.clone())?;
    let dir = cache.join("corpus/projects/fixture/app/c0");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("elm.json"), TEST_ELM_JSON).unwrap();
    std::fs::write(
        dir.join("src/Main.elm"),
        "module Main exposing (..)\n\n\nx : Int\nx =\n    1\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/Bad.elm"), "module Bad exposing (..)\n\n\nx =\n    (\n").unwrap();

    let entry = Entry {
        fields: BTreeMap::from([("commit".to_owned(), "c0".to_owned())]),
        deps: vec!["elm/core@1.0.5".into(), "elm/json@1.1.3".into()],
        status: "included".into(),
        ..Entry::default()
    };
    let manifest = Manifest {
        snapshot_date: "2026-11-23".into(),
        snapshot_sha256: "0".repeat(64),
        projects: BTreeMap::from([("fixture/app".to_owned(), entry.clone())]),
        ..Manifest::default()
    };
    let modules = module_paths(&dir).unwrap();
    let extra = key_extra(&manifest.snapshot_sha256, &entry);
    let spec = RunSpec { key_extra: &extra, ..RunSpec::default() };
    oracle
        .run_with(&dir, Variant::Pristine, &modules, &spec)
        .expect("the oracle builds the fixture");

    // The dependencies' sources, where `corpus fetch` puts them (nuni checks them too).
    let packages = oracle.ensure_elm_home().expect("the oracle's home").join("0.19.1/packages");
    for dep in nuni_suite::header::TEST_APP_DEPENDENCIES {
        copy_dir(&packages.join(dep), &cache.join("corpus/src").join(dep));
    }

    let repo = tmp.join("repo");
    std::fs::create_dir_all(repo.join("parity")).unwrap();
    std::fs::write(repo.join("parity/corpus.toml"), manifest.render()).unwrap();
    Some((repo, cache, dir))
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

fn corpus_check(repo: &Path, cache: &Path, args: &[&str], inject: Option<&str>) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nuni_parity"));
    cmd.args(["corpus", "check"]).args(args).current_dir(repo).env("NUNI_CACHE", cache);
    // The fixture has no typed build: through Syntax unless a test names a phase (the
    // default, Types, compares types too).
    if !args.contains(&"--through") {
        cmd.args(["--through", "syntax"]);
    }
    match inject {
        Some(m) => cmd.env("NUNI_PARITY_INJECT_INTERNAL", m),
        None => cmd.env_remove("NUNI_PARITY_INJECT_INTERNAL"),
    };
    let out = cmd.output().expect("run nuni_parity");
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().expect("an exit code"), text)
}

const SUMMARY: &str = "corpus check through syntax: 1 members, 2 modules match, 0 mismatches, \
                       0 internal errors, 0 not compared, 0 unjudged (1 rejections differ in first-error position)\n\
             \x20 first errors as Elm's: syntax 0/1\n";

#[test]
fn a_matching_corpus_exits_0() {
    let Some((repo, cache, _)) = fixture("corpus-check-match") else { return };
    assert_eq!(corpus_check(&repo, &cache, &[], None), (0, SUMMARY.to_owned()));
    // Through Names too: neither module imports anything.
    let (code, out) = corpus_check(&repo, &cache, &["--through", "names"], None);
    assert_eq!(
        (code, out.as_str()),
        (0, SUMMARY.replace("through syntax", "through names").as_str())
    );
}

#[test]
fn a_names_phase_internal_error_is_projected_away_but_fails_the_run() {
    let Some((repo, cache, _)) = fixture("corpus-check-internal") else { return };
    let (code, out) = corpus_check(&repo, &cache, &[], Some("Main"));
    assert_eq!(
        (code, out.as_str()),
        (
            1,
            "INTERNAL fixture/app Main: nuni internal error (after syntax)\n\
             corpus check through syntax: 1 members, 2 modules match, 0 mismatches, \
             1 internal errors, 0 not compared, 0 unjudged (1 rejections differ in first-error position)\n\
             \x20 first errors as Elm's: syntax 0/1\n"
        )
    );
}

#[test]
fn an_unbuilt_member_is_not_compared_through_any_phase() {
    let Some((repo, cache, dir)) = fixture("corpus-check-unbuilt") else { return };
    // A changed source has no cached build under its new key.
    std::fs::write(dir.join("src/Main.elm"), "module Main exposing (..)\n\n\nx =\n    2\n")
        .unwrap();
    let (code, out) = corpus_check(&repo, &cache, &[], None);
    assert_eq!(
        (code, out.as_str()),
        (
            2,
            "NOT COMPARED fixture/app: never built (run `corpus build`)\n\
             corpus check through syntax: 1 members, 0 modules match, 0 mismatches, \
             0 internal errors, 1 not compared, 0 unjudged (0 rejections differ in first-error position)\n\
             \x20 first errors as Elm's: no rejections\n"
        )
    );
    // Through Types the corpus compares verdicts (Gate A); an unbuilt member is still not
    // compared.
    let (code, out) = corpus_check(&repo, &cache, &["--through", "types"], None);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("corpus check through types: 1 members"), "{out}");
    assert!(out.contains("1 not compared"), "{out}");
}

#[test]
fn corpus_report_gives_the_yield_and_the_unannotated_share() {
    let Some((repo, cache, _)) = fixture("corpus-report") else { return };
    let out = Command::new(env!("CARGO_BIN_EXE_nuni_parity"))
        .args(["corpus", "report"])
        .current_dir(&repo)
        .env("NUNI_CACHE", &cache)
        .output()
        .expect("run nuni_parity");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "corpus: 1 of 1 members included (100.0%), 2 modules, 11 lines\n\
         \x20 top-level definitions: 2, unannotated: 1 (50.0%)\n"
    );
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn an_internal_error_on_a_syntax_rejected_module_still_fails_the_run() {
    let Some((repo, cache, _)) = fixture("corpus-check-internal-bad") else { return };
    // `Bad` is rejected in Syntax, so the internal error decides nothing, but it is a bug.
    let (code, out) = corpus_check(&repo, &cache, &[], Some("Bad"));
    assert_eq!(
        (code, out.as_str()),
        (
            1,
            "INTERNAL fixture/app Bad: nuni internal error (after syntax)\n\
             corpus check through syntax: 1 members, 2 modules match, 0 mismatches, \
             1 internal errors, 0 not compared, 0 unjudged (1 rejections differ in first-error position)\n\
             \x20 first errors as Elm's: syntax 0/1\n"
        )
    );
    // `check` takes no build options.
    assert_eq!(corpus_check(&repo, &cache, &["--jobs", "2"], None).0, 2);
}

#[test]
fn a_recorded_oracle_crash_is_ledgered_only_for_its_bytes_and_signature() {
    let Some((repo, cache, dir)) = fixture("corpus-check-crash") else { return };
    let oracle = nuni_parity::testing::oracle_or_skip(cache.clone()).unwrap();
    std::fs::write(
        repo.join("parity/ledger.toml"),
        "[[entry]]\nid = \"unannotated-oracle-crash\"\nkind = \"exclude\"\nversions = \"0.19.1\"\n\
         description = \"d\"\ntest = \"t\"\n",
    )
    .unwrap();
    // New bytes, never built: the crash recorded for them stands in for the build.
    std::fs::write(dir.join("src/Main.elm"), "module Main exposing (..)\n\n\nx =\n    2\n")
        .unwrap();
    let text = std::fs::read_to_string(repo.join("parity/corpus.toml")).unwrap();
    let manifest = Manifest::parse(&text).unwrap();
    let entry = &manifest.projects["fixture/app"];
    let extra = key_extra(&manifest.snapshot_sha256, entry);
    let modules = module_paths(&dir).unwrap();
    let key = oracle.input_key(&dir, Variant::Pristine, &modules, &extra).unwrap();
    let record = |crash: String| {
        let mut m = manifest.clone();
        m.projects.get_mut("fixture/app").unwrap().fields.insert("pristine-crash".into(), crash);
        std::fs::write(repo.join("parity/corpus.toml"), m.render()).unwrap();
    };
    let vector =
        "elm-0.19.1: ./Data/Vector/Generic/Mutable.hs:703 (modify): index out of bounds (3,3)";

    record(format!("{key} {vector}"));
    let (code, out) = corpus_check(&repo, &cache, &[], None);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            format!(
                "LEDGER unannotated-oracle-crash: fixture/app {vector}\n\
                 ledger unannotated-oracle-crash: fired 1 time\n\
                 corpus check through syntax: 1 members, 0 modules match, 0 mismatches, \
                 0 internal errors, 0 not compared, 0 unjudged (0 rejections differ in first-error position)\n\
             \x20 first errors as Elm's: no rejections\n"
            )
            .as_str()
        )
    );
    // nuni still checks a crashed member: its internal errors fail the run.
    let (code, out) = corpus_check(&repo, &cache, &[], Some("Main"));
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("INTERNAL fixture/app Main"), "{out}");
    // Recorded on other bytes: unbuilt.
    record(format!("{} {vector}", "0".repeat(key.len())));
    let (code, out) = corpus_check(&repo, &cache, &[], None);
    assert_eq!(code, 2, "{out}");
    assert!(out.starts_with("NOT COMPARED fixture/app: never built"), "{out}");
    // A crash no entry explains is not compared.
    record(format!("{key} elm-0.19.1: Map.!: given key is not an element in the map"));
    let (code, out) = corpus_check(&repo, &cache, &[], None);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.starts_with("NOT COMPARED fixture/app: the oracle crashed (not ledgered)"),
        "{out}"
    );
}
