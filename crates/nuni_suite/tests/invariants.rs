//! I7 and I8/I12 on the frozen suite (plan E1): every conformance test and bank program
//! passes recheck, and records the same entries under all six configurations.

use std::path::{Path, PathBuf};

use nuni_driver::{Options, Retain, check};
use nuni_suite::header::test_cases;
use nuni_suite::invariants::{deterministic, recheck};
use nuni_suite::runner::{CHECKED_THROUGH, load_case};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn holds(dir: &str, at_least: usize) {
    let prelude = repo().join("tests/prelude");
    let cases = test_cases(&repo().join(dir)).expect("lists the tests");
    assert!(cases.len() >= at_least, "only {} tests in {dir}", cases.len());
    let (mut problems, mut modules) = (Vec::new(), 0);
    for case in &cases {
        let project = load_case(case, &prelude).expect("loads").project;
        let options = Options { retain: Retain::TypedIr, ..Options::default() };
        let r = recheck(&project, &check(&project, &options), CHECKED_THROUGH);
        modules += r.modules;
        problems.extend(r.problems.into_iter().map(|p| format!("{case:?}: {p}")));
        if let Err(e) = deterministic(&project) {
            problems.push(format!("{case:?}: {e}"));
        }
    }
    assert!(modules > at_least, "only {modules} accepted modules rechecked in {dir}");
    assert!(
        problems.is_empty(),
        "{} problems, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}

#[test]
fn conformance_rechecks_and_is_deterministic() {
    holds("tests/conformance", 278);
}

#[test]
fn the_bank_rechecks_and_is_deterministic() {
    holds("tests/bank", 1_000);
}
