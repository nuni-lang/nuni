//! Dependencies are checked through Types (milestone 4). Elm built every dependency package,
//! so a dependency module's own Types errors do not reject it (`Module::trusted` in the driver):
//! each is either a nuni bug or an Elm accident Elm accepts. This test keeps that set to the
//! known accidents, so a nuni bug in a dependency cannot hide behind the trust.
use nuni_driver::{Options, Retain, check};
use std::collections::BTreeSet;

/// Dependency modules with Types errors that Elm 0.19.1 accepts, each an Elm implementation
/// accident (`docs/elm-legacy-decisions.md`).
const KNOWN: &[&str] = &[
    // An unannotated recursive group Elm's solver accepts though it is ill-typed.
    "mdgriffith/elm-markup Mark.Edit",
];

#[test]
fn only_known_elm_accidents_have_types_errors_in_dependencies() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let src = nuni_parity::oracle::default_cache_root().unwrap().join("corpus/src");
    let mut found = BTreeSet::new();
    for m in &members {
        let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&m.solution) };
        let Ok((project, _)) = nuni_elm_project::load_with(&m.dir, &pkgs) else { continue };
        let names: Vec<String> = project.packages.iter().map(|p| p.name.clone()).collect();
        let root = project.root;
        let options = Options {
            retain: Retain::InterfacesOnly,
            through: nuni_base::Phase::Types,
            ..Options::default()
        };
        let result = nuni_base::on_big_stack(move || check(&project, &options));
        for o in result.modules.iter().filter(|o| o.package != root) {
            assert_ne!(
                o.verdict,
                nuni_driver::Verdict::Internal,
                "{} {}",
                names[o.package],
                o.name
            );
            if o.diagnostics.iter().any(|d| d.phase == nuni_base::Phase::Types) {
                found.insert(format!("{} {}", names[o.package], o.name));
            }
        }
    }
    let known: BTreeSet<String> = KNOWN.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(found, known, "dependency modules with Types errors");
}
