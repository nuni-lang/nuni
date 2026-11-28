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
        let root = project.root;
        let result = nuni_base::on_big_stack(move || check(&project, &options));
        for o in &result.modules {
            let Some(t) = &o.typed else { continue };
            let outcome = nuni_recheck::recheck(t, &result.interfaces);
            // Accepted and free of Types errors (a dependency's Types errors do not reject it,
            // since Elm built it: its typed IR is then partly poison).
            let type_errors = o.diagnostics.iter().any(|d| d.phase == nuni_base::Phase::Types);
            if o.verdict != nuni_driver::Verdict::Accept || type_errors {
                continue;
            }
            modules += 1;
            typed_exprs += t
                .expr_type
                .iter()
                .filter(|&&ty| !matches!(t.types.view(ty), nuni_ir::TypeView::Error))
                .count();
            // The root package only: a dependency may import a trusted dependency module with
            // Types errors, whose poison then reaches it.
            if o.package == root
                && let Err(e) = nuni_recheck::poison_free(t)
            {
                problems.push(format!("{} {}: accepted, but {}", m.key, o.name, e.message));
            }
            if let Err(errors) = outcome {
                problems.push(format!(
                    "{} {}: {:?}",
                    m.key,
                    o.name,
                    &errors[..errors.len().min(3)]
                ));
            }
        }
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
