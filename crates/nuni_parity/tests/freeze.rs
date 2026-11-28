//! `nuni_parity freeze` (architecture: Conformance tests): it writes the oracle's answers into
//! a test's headers, a second run changes nothing, a frozen answer the oracle contradicts is
//! refused rather than rewritten, and the frozen test then passes `nuni_suite`'s runner.

use std::path::{Path, PathBuf};
use std::process::Command;

fn freeze(repo: &Path, cache: &Path) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni_parity"))
        .args(["freeze", "tests/conformance"])
        .current_dir(repo)
        .env("NUNI_CACHE", cache)
        .output()
        .expect("run nuni_parity");
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().expect("an exit code"), text)
}

#[test]
fn freeze_writes_once_and_never_rewrites() {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("freeze");
    let cache = tmp.join("cache");
    if nuni_parity::testing::oracle_or_skip(cache.clone()).is_none() {
        return;
    }
    let repo = tmp.join("repo");
    let _ = std::fs::remove_dir_all(&repo);
    let tests = repo.join("tests/conformance/types");
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::create_dir_all(repo.join("parity")).unwrap();
    let real = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
    std::os::unix::fs::symlink(real.canonicalize().unwrap(), repo.join("tests/prelude")).unwrap();
    let ok = tests.join("ok.elm");
    let bad = tests.join("bad.elm");
    std::fs::write(&ok, "-- nuni-test: types.call\n-- expect: accept\nmodule Main exposing (..)\n\n\nadd a b =\n    a + b\n").unwrap();
    std::fs::write(&bad, "-- nuni-test: types.list\n-- expect: reject types\nmodule Main exposing (..)\n\n\nzs =\n    [ 1, \"a\" ]\n").unwrap();

    let (code, out) = freeze(&repo, &cache);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("freeze: 3 lines written into 2 tests"), "{out}");
    let ok_text = std::fs::read_to_string(&ok).unwrap();
    assert!(ok_text.starts_with("-- nuni-test: types.call\n-- expect: accept\n-- expect-type: add : number0 -> number0 -> number0\n-- expect-resolved: add = elm/core:Basics.add ; elm/core:Basics.add(_,_)\nmodule"), "{ok_text}");
    assert!(std::fs::read_to_string(&bad).unwrap().contains("-- expect-region: 5:10-5:13\n"));
    // Frozen, the tests pass nuni's own runner.
    let run = nuni_suite::runner::run(
        &repo.join("tests/conformance"),
        &real,
        nuni_suite::runner::CHECKED_THROUGH,
    )
    .unwrap();
    assert_eq!((run.tests, run.failures.len()), (2, 0), "{:?}", run.failures);

    // A second run writes nothing.
    let (code, out) = freeze(&repo, &cache);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("freeze: 0 lines written into 0 tests"), "{out}");

    // A frozen answer the oracle contradicts is refused, and the file is left as it is.
    let wrong = ok_text.replace("number0 -> number0 -> number0", "number0 -> number0");
    std::fs::write(&ok, &wrong).unwrap();
    let (code, out) = freeze(&repo, &cache);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("REFUSED types/ok.elm: Main.add"), "{out}");
    assert_eq!(std::fs::read_to_string(&ok).unwrap(), wrong);
}
