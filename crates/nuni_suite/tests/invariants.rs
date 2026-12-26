//! I7 and I8/I12 on the frozen suite: every conformance test and bank program
//! passes recheck, and records the same entries under all six configurations.

use std::path::{Path, PathBuf};

use nuni_driver::{Options, Retain, check};
use nuni_suite::header::{TestCase, test_cases};
use nuni_suite::invariants::{deterministic, recheck};
use nuni_suite::runner::{CHECKED_THROUGH, load_case};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `at_least` tests in `dir`, and `rechecked` accepted root modules among them (most
/// conformance tests are rejections: 131 of 326 were accepted at E1).
fn holds(dir: &str, at_least: usize, rechecked: usize) {
    let cases = test_cases(&repo().join(dir)).expect("lists the tests");
    assert!(cases.len() >= at_least, "only {} tests in {dir}", cases.len());
    let part = |cases: &[TestCase]| {
        let (mut problems, mut modules) = (Vec::new(), 0);
        for case in cases {
            let project = load_case(case).expect("loads").project;
            let options = Options { retain: Retain::TypedIr, ..Options::default() };
            let r = recheck(&project, &check(&project, &options), CHECKED_THROUGH);
            modules += r.root_modules;
            problems.extend(r.problems.into_iter().map(|p| format!("{case:?}: {p}")));
            if let Err(e) = deterministic(&project) {
                problems.push(format!("{case:?}: {e}"));
            }
        }
        (problems, modules)
    };
    let (problems, modules) = std::thread::scope(|s| {
        let parts = cases.chunks(cases.len().div_ceil(4)).map(|c| s.spawn(|| part(c)));
        let done = parts.collect::<Vec<_>>().into_iter().map(|t| t.join().expect("a part"));
        done.fold((Vec::new(), 0), |(p, m), (q, n)| ([p, q].concat(), m + n))
    });
    // The tests' own modules (the library's are rechecked too, but are not what is counted).
    assert!(modules >= rechecked, "only {modules} accepted root modules rechecked in {dir}");
    assert!(
        problems.is_empty(),
        "{} problems, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

#[test]
fn conformance_rechecks_and_is_deterministic() {
    holds("tests/conformance", 278, 120);
}

#[test]
fn the_bank_rechecks_and_is_deterministic() {
    holds("tests/bank", 1_000, 500);
}
