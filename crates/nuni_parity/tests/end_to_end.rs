//! Milestone 1's end-to-end acceptance: nuni against elm 0.19.1 on every `m1-*` fixture, the
//! checks failing when they should, the conformance tests, and spec coverage.
//!
//! Needs the Linux x86-64 oracle; elsewhere it skips visibly, and `NUNI_REQUIRE_ORACLE=1`
//! turns a skip into a failure.

use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_parity::oracle::Oracle;
use nuni_parity::run::{Hooks, run_project};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn oracle() -> Option<Oracle> {
    nuni_parity::testing::oracle_or_skip(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("e2e"))
}

fn m1_fixtures() -> Vec<PathBuf> {
    nuni_parity::testing::m1_fixtures(&repo())
}

#[test]
fn every_m1_fixture_matches_the_oracle() {
    let Some(o) = oracle() else { return };
    nuni_base::on_big_stack(|| {
        for dir in m1_fixtures() {
            let r = run_project(&o, &dir, Phase::Types, &Hooks::default()).expect("run");
            assert_eq!(
                r.exit_code(),
                0,
                "{}: mismatches {:?}, not compared {:?}",
                dir.display(),
                r.mismatches,
                r.not_comparable
            );
            assert!(r.matched >= 1, "{}: nothing was compared", dir.display());
        }
    });
}

#[test]
fn x_equals_one_is_number0_on_both_sides() {
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/m1-literals");
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &Hooks::default()))
        .expect("run");
    for side in [&r.oracle, &r.nuni] {
        assert_eq!(side[0].types.get("x").map(String::as_str), Some("number0"), "{side:?}");
    }
}

#[test]
fn a_corrupted_nuni_record_is_a_mismatch() {
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/m1-identity");
    let hooks = Hooks { corrupt_nuni_types: true, ..Hooks::default() };
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &hooks)).expect("run");
    assert_eq!(r.exit_code(), 1);
    assert!(r.mismatches.iter().any(|m| m.starts_with("Main.")), "{:?}", r.mismatches);
}

#[test]
fn a_corrupted_nuni_resolution_is_a_mismatch() {
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/m1-identity");
    let hooks = Hooks { corrupt_nuni_resolved: true, ..Hooks::default() };
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Names, &hooks)).expect("run");
    assert_eq!(r.exit_code(), 1);
    assert!(
        r.mismatches.iter().any(|m| m.starts_with("Main.") && m.contains("resolves")),
        "{:?}",
        r.mismatches
    );
    // Uncorrupted, the same project matches with Check R run.
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Names, &Hooks::default()))
        .expect("run");
    assert_eq!(r.exit_code(), 0, "{:?}", r.mismatches);
    assert!(r.nuni.iter().all(|n| !n.resolved.is_empty()), "nuni digested every module");
}

#[test]
fn an_inconsistent_typed_ir_is_a_mismatch() {
    // I7 in the gate: a recheck failure fails the run, not only a unit test.
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/m1-literals");
    let hooks = Hooks { corrupt_typed_ir: true, ..Hooks::default() };
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &hooks)).expect("run");
    assert_eq!(r.exit_code(), 1);
    assert!(r.mismatches.iter().any(|m| m.starts_with("recheck app Main")), "{:?}", r.mismatches);
}

#[test]
fn a_module_rejected_at_types_is_not_rechecked() {
    // A failed annotation poisons only the two roots, so a rejected module's typed IR is not
    // consistent: recheck runs on accepted modules (the plan), and this matches Elm.
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/m4-annotation-mismatch");
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &Hooks::default()))
        .expect("run");
    assert_eq!(r.exit_code(), 0, "{:?}", r.mismatches);
}

#[test]
fn a_module_missing_from_one_side_is_a_mismatch() {
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/m1-literals");
    let hooks = Hooks { drop_nuni_module: Some("Main".into()), ..Hooks::default() };
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &hooks)).expect("run");
    assert_eq!(r.exit_code(), 1);
    assert!(
        r.mismatches.iter().any(|m| m.starts_with("Main: no record from nuni")),
        "{:?}",
        r.mismatches
    );
}

#[test]
fn conformance_tests_pass_against_nuni_and_the_oracle() {
    let Some(o) = oracle() else { return };
    let outcomes = nuni_base::on_big_stack(|| {
        nuni_parity::conformance::run_all(
            &o,
            &repo().join("tests/conformance"),
            Phase::Types,
            &Default::default(),
        )
    })
    .expect("conformance");
    assert!(outcomes.len() >= 3);
    for t in &outcomes {
        assert_eq!(
            t.report.exit_code(),
            0,
            "{}: {:?} {:?}",
            t.name,
            t.report.mismatches,
            t.report.not_comparable
        );
    }
}

#[test]
fn every_spec_rule_is_tested_and_every_cited_rule_exists() {
    let problems = nuni_parity::conformance::spec_coverage(
        &repo().join("docs/spec"),
        &repo().join("tests/conformance"),
    )
    .expect("spec coverage");
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn ordinary_leading_comments_are_not_headers() {
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/plain-leading-comment");
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &Hooks::default()))
        .expect("run");
    assert_eq!(r.exit_code(), 0, "{:?}", r.mismatches);
}

#[test]
fn an_empty_module_is_rejected_on_both_sides() {
    // An empty file can carry no `-- expect:` header, so it is not an `m1-*` fixture.
    let Some(o) = oracle() else { return };
    let dir = repo().join("tests/parity-fixtures/empty-module");
    let r = nuni_base::on_big_stack(|| run_project(&o, &dir, Phase::Types, &Hooks::default()))
        .expect("run");
    assert_eq!(r.exit_code(), 0, "{:?} {:?}", r.mismatches, r.not_comparable);
    assert!(r.matched >= 1);
}
