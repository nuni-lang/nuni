//! I7 on the corpus (milestone 4): every module of every corpus member, checked through Types
//! with its dependencies, has a typed IR that `nuni_recheck` accepts. Poisoned parts are
//! consistent too, so rejected modules are rechecked as well; the count of expressions with a
//! real (non-poison) type shows the rules had something to check. Needs the fetched corpus.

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
        let result = nuni_base::on_big_stack(move || check(&project, &options));
        for o in &result.modules {
            let Some(t) = &o.typed else { continue };
            modules += 1;
            typed_exprs += t
                .expr_type
                .iter()
                .filter(|&&ty| !matches!(t.types.view(ty), nuni_ir::TypeView::Error))
                .count();
            if let Err(errors) = nuni_recheck::recheck(t, &result.interfaces) {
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
    assert!(modules > 13_000, "only {modules} modules");
    assert!(typed_exprs > 10_000, "only {typed_exprs} typed expressions: nothing was checked");
    assert!(
        problems.is_empty(),
        "{} fail, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}
