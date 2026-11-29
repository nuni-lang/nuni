//! The self-snapshot recorder on the whole frozen suite (plan E1, checkpoint 1): every
//! conformance test and bank program records the same entries twice, with both retention
//! modes agreeing on verdicts and diagnostics.

use std::path::{Path, PathBuf};

use nuni_driver::Options;
use nuni_suite::header::test_cases;
use nuni_suite::runner::load_case;
use nuni_suite::snapshot::record;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn records_twice_alike(dir: &str, at_least: usize) {
    let prelude = repo().join("tests/prelude");
    let cases = test_cases(&repo().join(dir)).expect("lists the tests");
    assert!(cases.len() >= at_least, "only {} tests in {dir}", cases.len());
    let options = Options { threads: 1, ..Options::default() };
    for case in &cases {
        let loaded = load_case(case, &prelude).expect("loads");
        let a = record(&loaded.project, &options).unwrap_or_else(|e| panic!("{case:?}: {e}"));
        let b = record(&loaded.project, &options).unwrap_or_else(|e| panic!("{case:?}: {e}"));
        assert!(!a.is_empty(), "{case:?}: nothing recorded");
        assert!(a == b, "{case:?}: two recordings differ");
    }
}

#[test]
fn conformance_records_alike() {
    records_twice_alike("tests/conformance", 278);
}

#[test]
fn the_bank_records_alike() {
    records_twice_alike("tests/bank", 1_000);
}
