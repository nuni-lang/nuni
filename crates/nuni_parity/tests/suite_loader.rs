//! Until M7, `nuni_suite`'s loader must build the same `Project` as `nuni_elm_project` for
//! every conformance test (architecture: Conformance tests, "Loader"): the vendored prelude
//! against the oracle's home, which holds the same packages. Also checks the prelude is the
//! home's packages byte for byte.

use std::path::{Path, PathBuf};

use nuni_suite::header::{TEST_ELM_JSON, TestCase, test_cases};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_suite_loader_builds_what_the_elm_loader_builds() {
    let Some(oracle) =
        nuni_parity::testing::oracle_or_skip(nuni_parity::oracle::default_cache_root().unwrap())
    else {
        return;
    };
    let packages = oracle.ensure_elm_home().expect("the oracle's home").join("0.19.1/packages");
    let pkgs = nuni_elm_project::Packages { root: &packages, solution: None };
    let prelude = repo().join("tests/prelude");
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("suite-loader");
    let mut problems = Vec::new();
    // Every test the frozen suite loads: the conformance tests and the bank.
    let mut cases = test_cases(&repo().join("tests/conformance")).unwrap();
    cases.extend(test_cases(&repo().join("tests/bank")).unwrap());
    for case in &cases {
        let (ours, dir) = match case {
            TestCase::Dir(d) => (nuni_suite::load::load(d, &prelude), d.clone()),
            TestCase::File(f) => {
                let d = scratch.join(f.file_name().unwrap());
                std::fs::create_dir_all(d.join("src")).unwrap();
                std::fs::write(d.join("elm.json"), TEST_ELM_JSON).unwrap();
                std::fs::copy(f, d.join("src/Main.elm")).unwrap();
                (nuni_suite::load::load_file(std::fs::read(f).unwrap(), &prelude), d)
            }
        };
        let theirs = nuni_elm_project::load_with(&dir, &pkgs).map(|(p, _)| p);
        match (ours, theirs) {
            (Ok(a), Ok(b)) if format!("{a:?}") == format!("{b:?}") => {}
            (Ok(_), Ok(_)) => {
                problems.push(format!("{}: the projects differ", case.path().display()))
            }
            (a, b) => problems.push(format!(
                "{}: suite {:?}, elm loader {:?}",
                case.path().display(),
                a.err(),
                b.err().map(|e| e.0)
            )),
        }
    }
    assert!(cases.len() >= 278);
    assert!(problems.is_empty(), "{problems:#?}");
    // The prelude is the home's packages.
    for p in nuni_suite::header::TEST_APP_DEPENDENCIES {
        let ours = prelude.join(p);
        let home = packages.join(p);
        let mut files = Vec::new();
        collect(&ours, &mut files);
        assert!(files.len() > 2, "{p}: empty");
        for f in &files {
            let rel = f.strip_prefix(&ours).unwrap();
            assert_eq!(
                std::fs::read(f).ok(),
                std::fs::read(home.join(rel)).ok(),
                "{p}/{}",
                rel.display()
            );
        }
    }
}

fn collect(d: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() { collect(&p, out) } else { out.push(p) }
    }
}
