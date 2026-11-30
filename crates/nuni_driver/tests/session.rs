//! `Session::analyze` against `check` (plan E2, the per-module path): a module analyzed in a
//! session gets the verdict and diagnostics `check` gives it in the project where it stands in
//! for the module of its name.

use nuni_base::Phase;
use nuni_driver::{ModuleSource, Options, Package, Project, Session, check};

fn project(modules: &[(&str, &str)]) -> Project {
    let modules = modules
        .iter()
        .map(|(name, src)| ModuleSource {
            name: (*name).to_owned(),
            bytes: src.as_bytes().to_vec(),
            in_source_dir: true,
        })
        .collect();
    Project {
        packages: vec![Package { name: "app".into(), modules, ..Package::default() }],
        root: 0,
    }
}

/// `new` (module `A`) checked in place of the old `A` among `old`, and analyzed by a session
/// over `old`: the same verdict and diagnostics (compared without file IDs).
fn agrees(old: &[(&str, &str)], new: &str) {
    let mut replaced: Vec<(&str, &str)> = old.iter().filter(|(n, _)| *n != "A").copied().collect();
    replaced.push(("A", new));
    let shown = |ds: &[nuni_base::Diagnostic]| -> Vec<String> {
        ds.iter()
            .map(|d| {
                format!(
                    "{:?} {:?} {}-{} {}",
                    d.kind, d.code, d.primary.start, d.primary.end, d.message
                )
            })
            .collect()
    };
    let expected = check(&project(&replaced), &Options::default());
    let a = expected.modules.iter().find(|m| m.name == "A").expect("A is read");
    let old = project(old);
    let session = Session::new(&old, check(&old, &Options::default()));
    let bytes = new.as_bytes().to_vec();
    let out = nuni_base::on_big_stack(|| session.analyze(bytes, 0, Phase::Main));
    assert_eq!(out.verdict, a.verdict);
    assert_eq!(shown(&out.diagnostics), shown(&a.diagnostics));
}

const OLD_A: &str = "module A exposing (..)\n\n\ntype T\n    = T1\n    | T2\n\n\nv =\n    T1\n";

#[test]
fn a_broken_module_importing_itself_is_not_recovered_against_its_old_self() {
    // regress: E2-CP3-R1-B1 (the session read the old module's verdict and interface)
    let new = "module A exposing (..)\n\nimport A exposing (T(..))\n\n\nf : T\nf =\n    T2\n\n\ng =\n    (\n";
    agrees(&[("A", OLD_A)], new);
}

#[test]
fn a_broken_module_reaching_itself_through_another_is_not_recovered() {
    // regress: E2-CP3-R1-B1
    let b = "module B exposing (..)\n\nimport A exposing (T)\n\n\ntype alias U =\n    T\n";
    // Recovered against B's old verdict, `T2` (the old A's) would be unknown here.
    let new =
        "module A exposing (..)\n\nimport B exposing (U)\n\n\nx : U\nx =\n    T2\n\n\ng =\n    (\n";
    agrees(&[("A", OLD_A), ("B", b)], new);
}

#[test]
fn a_clean_module_agrees_with_check() {
    let new = "module A exposing (..)\n\n\ntype T\n    = T1\n\n\nw =\n    T1\n";
    agrees(&[("A", OLD_A)], new);
}
