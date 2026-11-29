//! I7 on the corpus (milestone 4): every module nuni accepts, of every corpus member checked
//! through Types with its dependencies, has a typed IR that `nuni_recheck` accepts. A rejected
//! module is rechecked too, for robustness (it must not panic), but its result is not judged:
//! inference poisons only the two roots of a failed unification. The count of expressions with
//! a real (non-poison) type in accepted modules shows the rules had something to check. Needs
//! the fetched corpus.

use nuni_driver::{Options, Retain, check};

#[test]
fn every_corpus_module_passes_recheck() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let src = nuni_parity::oracle::default_cache_root().unwrap().join("corpus/src");
    let (mut modules, mut typed_exprs, mut problems) = (0usize, 0usize, Vec::new());
    for m in &members {
        let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&m.solution) };
        let Ok((project, _)) = nuni_elm_project::load_with(&m.dir, &pkgs) else { continue };
        let options = Options {
            retain: Retain::TypedIr,
            through: nuni_base::Phase::Types,
            ..Options::default()
        };
        let result = nuni_base::on_big_stack(|| check(&project, &options));
        let r = nuni_suite::invariants::recheck(&project, &result, nuni_base::Phase::Types);
        modules += r.modules;
        typed_exprs += r.typed_exprs;
        problems.extend(r.problems.into_iter().map(|p| format!("{}: {p}", m.key)));
    }
    eprintln!("{modules} modules rechecked, {typed_exprs} expressions with a real type");
    assert!(modules > 13_000, "only {modules} accepted modules");
    // 6,421 at M4 CP1 (literals, variables, lambdas, calls), 51,633 at CP2 (`if`, `case`,
    // lists, tuples, negation, constructors), 55,509 at CP3 (patterns, `let`), 58,293 at CP4
    // (records, aliases), 99,994 at CP5 imports, 25,986,511 with dependencies through Types
    // (CP5): raise this floor as it grows.
    assert!(typed_exprs > 25_000_000, "only {typed_exprs} typed expressions: nothing was checked");
    assert!(
        problems.is_empty(),
        "{} fail, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}
