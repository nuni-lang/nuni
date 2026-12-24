//! I7 and I8/I12 on the frozen suite (plan E1): every conformance test and bank program
//! passes recheck, and records the same entries under all six configurations.

use std::path::{Path, PathBuf};

use elmx_driver::{Options, Retain, check};
use elmx_suite::header::test_cases;
use elmx_suite::invariants::{deterministic, recheck};
use elmx_suite::runner::{CHECKED_THROUGH, load_case};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `at_least` tests in `dir`, and `rechecked` accepted root modules among them (most
/// conformance tests are rejections: 131 of 326 were accepted at E1).
fn holds(dir: &str, at_least: usize, rechecked: usize) {
    let prelude = repo().join("tests/prelude");
    let cases = test_cases(&repo().join(dir)).expect("lists the tests");
    assert!(cases.len() >= at_least, "only {} tests in {dir}", cases.len());
    let (mut problems, mut modules) = (Vec::new(), 0);
    for case in &cases {
        let project = load_case(case, &prelude).expect("loads").project;
        let options = Options { retain: Retain::TypedIr, ..Options::default() };
        let r = recheck(&project, &check(&project, &options), CHECKED_THROUGH);
        modules += r.root_modules;
        problems.extend(r.problems.into_iter().map(|p| format!("{case:?}: {p}")));
        if let Err(e) = deterministic(&project) {
            problems.push(format!("{case:?}: {e}"));
        }
    }
    // The tests' own modules (the prelude's are rechecked too, but are not what is counted).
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
