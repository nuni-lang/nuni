//! Every `tests/parity-fixtures/m1-*` fixture checked by nuni against its `-- expect:` header,
//! and I12: outputs are identical under two interner seeds.

use std::path::{Path, PathBuf};

use nuni_driver::{Options, Retain, Verdict, check};
use nuni_parity::conformance::{Expect, parse_header};
use nuni_parity::normtype::same;
use nuni_parity::nuni_side::module_types;

fn fixtures() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity-fixtures");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("fixtures dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("m1-")))
        .collect();
    out.sort();
    assert!(out.len() >= 14, "expected the M1 fixtures, found {}", out.len());
    out
}

#[test]
fn every_m1_fixture_matches_its_header() {
    for dir in fixtures() {
        let src = std::fs::read_to_string(dir.join("src/Main.elm")).expect("Main.elm");
        let header = parse_header(&src).expect("header");
        let project = nuni_elm_project::load(&dir).expect("load");
        let result = check(&project, &Options { retain: Retain::TypedIr, ..Options::default() });
        let m = &result.modules[0];
        let want = match header.expect.expect("every fixture states its verdict") {
            Expect::Accept => Verdict::Accept,
            Expect::Reject(p) => Verdict::Reject(p),
        };
        assert_eq!(m.verdict, want, "{}: diagnostics {:?}", dir.display(), m.diagnostics);
        let types = module_types(m, &result.interner);
        for (def, ty) in &header.types {
            let got =
                types.get(def).unwrap_or_else(|| panic!("{}: no type for {def}", dir.display()));
            assert!(
                same(got, ty).expect("parse"),
                "{}: {def} is {got}, expected {ty}",
                dir.display()
            );
        }
    }
}

/// Everything observable about one run: types and rendered diagnostics, per module.
fn observable(dir: &Path, seed: Option<u64>) -> String {
    let project = nuni_elm_project::load(dir).expect("load");
    let result = check(
        &project,
        &Options { retain: Retain::TypedIr, interner_seed: seed, ..Options::default() },
    );
    let mut out = String::new();
    for m in &result.modules {
        out.push_str(&format!(
            "{} {:?} {:?}\n",
            m.name,
            m.verdict,
            module_types(m, &result.interner)
        ));
        for d in &m.diagnostics {
            out.push_str(&format!(
                "  {:?} {:?} {:?} {:?} {}\n",
                d.kind, d.phase, d.code, d.primary, d.message
            ));
        }
        if let Some(t) = &m.typed {
            for (i, def) in t.hir.defs.iter_enumerated() {
                let ty = nuni_ir::display_type(&t.types, t.def_scheme[i].ty, &result.interner);
                out.push_str(&format!("  {} : {ty}\n", result.interner.resolve(def.name)));
            }
        }
    }
    out
}

#[test]
fn outputs_do_not_depend_on_symbol_numbering() {
    for dir in fixtures() {
        let plain = observable(&dir, None);
        assert_eq!(plain, observable(&dir, Some(1)), "{}", dir.display());
        assert_eq!(plain, observable(&dir, Some(2)), "{}", dir.display());
    }
}
