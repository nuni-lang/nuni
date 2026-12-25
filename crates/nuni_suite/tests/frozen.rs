//! The frozen suite: nuni against every conformance test's and bank program's headers, with no
//! oracle, on the vendored prelude (architecture D20, layer 2). A wrong header of each kind
//! must fail it.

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

#[test]
fn every_bank_program_meets_its_headers() {
    let out = run(&repo().join("tests/bank"), &prelude(), CHECKED_THROUGH).unwrap();
    assert!(out.tests >= 1_000, "only {} programs", out.tests);
    assert!(out.failures.is_empty(), "{} failures: {:#?}", out.failures.len(), out.failures);
}

/// `test` (a conformance test file) with `extra` header lines added (an `-- expect:` or
/// `-- expect-region:` line replaces the test's own), run on its own from a file named after its contents.
fn planted(test: &str, extra: &str) -> Vec<String> {
    let text = std::fs::read_to_string(repo().join("tests/conformance").join(test)).unwrap();
    let len = nuni_suite::header::block_len(&text);
    let mut head: String = text[..len]
        .lines()
        .filter(|l| {
            // A line of a key that says one thing replaces the test's own.
            !["-- expect:", "-- expect-region:"]
                .iter()
                .any(|k| extra.starts_with(k) && l.starts_with(k))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    head.push_str(extra);
    let planted = format!("{head}{}", &text[len..]);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("planted");
    std::fs::create_dir_all(&dir).unwrap();
    let mut hash = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&planted, &mut hash);
    let file = dir.join(format!("{:016x}.nuni", std::hash::Hasher::finish(&hash)));
    std::fs::write(&file, planted).unwrap();
    run_case(&TestCase::File(file), &prelude(), CHECKED_THROUGH).unwrap()
}

#[test]
fn a_wrong_header_of_each_kind_fails() {
    // The test as it is passes; each wrong line fails it.
    assert_eq!(planted("types/call.nuni", ""), Vec::<String>::new());
    let wrong = |test, line: &str| {
        let f = planted(test, line);
        assert_eq!(f.len(), 1, "{line}: {f:?}");
    };
    wrong("types/call.nuni", "-- expect: reject types\n");
    wrong("types/call.nuni", "-- expect-type: add : elm/core:Basics.Int -> elm/core:Basics.Int\n");
    wrong("types/call.nuni", "-- expect-type: nothing : t0\n");
    wrong("names/operator-precedence.nuni", "-- expect-resolved: x = 0000\n");
    wrong("types/list-mismatch.nuni", "-- expect-region: 1:1-1:2\n");
    // A region on an accepted module: there is no first error.
    wrong("types/call.nuni", "-- expect-region: 1:1-1:2\n");
}

#[test]
fn regions_count_from_the_line_after_the_header() {
    // `"a"` in `    [ 1, "a" ]`, the fifth line once the two header lines are removed.
    assert_eq!(
        planted("types/list-mismatch.nuni", "-- expect-region: 5:10-5:13\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_header_in_any_module_is_judged() {
    // A directory test whose second module carries a wrong header.
    let src = repo().join("tests/conformance/names/own-operator");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("planted-dir");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::copy(src.join("elm.json"), dir.join("elm.json")).unwrap();
    for e in std::fs::read_dir(src.join("src")).unwrap().flatten() {
        std::fs::copy(e.path(), dir.join("src").join(e.file_name())).unwrap();
    }
    std::fs::write(
        dir.join("src/Extra.nuni"),
        "-- expect: reject types\nmodule Extra exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    let f = run_case(&TestCase::Dir(dir.clone()), &prelude(), CHECKED_THROUGH).unwrap();
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].starts_with("Extra: nuni says accept"), "{f:?}");
    std::fs::write(
        dir.join("src/Extra.nuni"),
        "-- expect: accept\nmodule Extra exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    assert_eq!(
        run_case(&TestCase::Dir(dir), &prelude(), CHECKED_THROUGH).unwrap(),
        Vec::<String>::new()
    );
}
