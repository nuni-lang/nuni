//! The frozen suite: nuni against every conformance test's headers, with no oracle, on the
//! vendored prelude (architecture D20, layer 2). A wrong header of each kind must fail it.

use std::path::{Path, PathBuf};

use nuni_suite::header::TestCase;
use nuni_suite::runner::{CHECKED_THROUGH, run, run_case};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn prelude() -> PathBuf {
    repo().join("tests/prelude")
}

#[test]
fn every_conformance_test_meets_its_headers() {
    let out = run(&repo().join("tests/conformance"), &prelude(), CHECKED_THROUGH).unwrap();
    assert!(out.tests >= 278, "only {} tests", out.tests);
    assert!(out.failures.is_empty(), "{} failures: {:#?}", out.failures.len(), out.failures);
}

/// `test` (a conformance test file) with `extra` header lines added, run on its own.
fn planted(test: &str, extra: &str) -> Vec<String> {
    let text = std::fs::read_to_string(repo().join("tests/conformance").join(test)).unwrap();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("planted");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(test.replace('/', "_"));
    let len = nuni_suite::header::block_len(&text);
    std::fs::write(&file, format!("{}{extra}{}", &text[..len], &text[len..])).unwrap();
    run_case(&TestCase::File(file), &prelude(), CHECKED_THROUGH).unwrap()
}

#[test]
fn a_wrong_header_of_each_kind_fails() {
    // The test as it is passes; each wrong line fails it.
    assert_eq!(planted("types/call.elm", ""), Vec::<String>::new());
    let wrong = |test, line: &str| {
        let f = planted(test, line);
        assert_eq!(f.len(), 1, "{line}: {f:?}");
    };
    wrong("types/call.elm", "-- expect: reject types\n");
    wrong("types/call.elm", "-- expect-type: add : elm/core:Basics.Int -> elm/core:Basics.Int\n");
    wrong("types/call.elm", "-- expect-type: nothing : t0\n");
    wrong("names/operator-precedence.elm", "-- expect-resolved: x = 0000\n");
    wrong("types/list-mismatch.elm", "-- expect-region: 1:1-1:2\n");
    // A region on an accepted module: there is no first error.
    wrong("types/call.elm", "-- expect-region: 1:1-1:2\n");
}

#[test]
fn the_right_region_passes() {
    // The first error nuni reports for the test, recorded as its header, passes.
    let f = planted("types/list-mismatch.elm", "-- expect-region: 1:1-1:2\n");
    let at = f[0].split("first error is at ").nth(1).unwrap().split(',').next().unwrap();
    assert_eq!(
        planted("types/list-mismatch.elm", &format!("-- expect-region: {at}\n")),
        Vec::<String>::new()
    );
}
