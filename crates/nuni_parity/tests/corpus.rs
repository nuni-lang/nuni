//! The corpus staging against the real oracle: a package root builds offline in a private
//! `ELM_HOME` whose `registry.dat` nuni wrote, using exactly the staged versions.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nuni_parity::corpus::registry::{Registry, Version, parse_pkg};
use nuni_parity::corpus::stage::{Home, Staged, source_dir};
use nuni_parity::oracle::{RunSpec, Variant};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn a_package_root_builds_offline_against_a_written_registry() {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("corpus-stage");
    // Start with an empty cache and store (the downloaded binary is kept), so the build really
    // runs Elm and the store really fills.
    for d in ["oracle/oracle", "oracle/work", "store", "homes", "corpus"] {
        let _ = std::fs::remove_dir_all(tmp.join(d));
    }
    let Some(o) = nuni_parity::testing::oracle_or_skip(tmp.join("oracle")) else { return };
    let Some(core) = nuni_parity::elm_package_dir("elm", "core", "1.0.5") else {
        assert!(!nuni_parity::oracle_required_env(), "elm/core 1.0.5 is not installed");
        return;
    };
    // A corpus holding elm/core 1.0.5's pristine source (no artifacts.dat).
    let corpus = tmp.join("corpus");
    let _ = std::fs::remove_dir_all(&corpus);
    let pkg = parse_pkg("elm/core").unwrap();
    let v = Version(1, 0, 5);
    let dest = source_dir(&corpus, &pkg, v);
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::copy(core.join("elm.json"), dest.join("elm.json")).unwrap();
    copy_dir(&core.join("src"), &dest.join("src"));
    // The registry, decoded from Elm's own file and re-encoded by nuni.
    let user = nuni_parity::user_elm_home().unwrap().join("0.19.1/packages/registry.dat");
    let mut reg = Registry::decode(&std::fs::read(user).unwrap()).unwrap();
    // The registry also lists a newer, unstaged elm/core 1.0.6: offline Elm must skip it and
    // use the staged 1.0.5 (it would fail looking for 1.0.6 otherwise).
    reg.versions.get_mut(&pkg).unwrap().insert(0, Version(1, 0, 6));
    let registry_dat = tmp.join("registry.dat");
    std::fs::write(&registry_dat, reg.encode()).unwrap();
    let staged = vec![Staged { pkg, version: v, fingerprint: BTreeMap::new() }];
    let home =
        Home::create(&tmp.join("homes"), &corpus, &tmp.join("store"), &registry_dat, "t", staged)
            .unwrap();
    let spec =
        RunSpec { elm_home: Some(&home.dir), key_extra: "elm/core@1.0.5", ..RunSpec::default() };
    let out = o
        .run_with(
            &repo().join("tests/parity-fixtures/corpus-pkg"),
            Variant::Pristine,
            &["src/A.elm".into()],
            &spec,
        )
        .expect("builds");
    assert_eq!(out.exit, 0, "{}", out.report);
    assert!(!out.cached, "the build ran");
    let pkgdir = home.dir.join("0.19.1/packages/elm/core");
    assert!(pkgdir.join("1.0.5/artifacts.dat").exists(), "Elm built elm/core in the home");
    assert!(!pkgdir.join("1.0.6").exists());
    // It is written back to the store once.
    assert_eq!(walk_count(&tmp.join("store")), 0);
    home.write_back(&tmp.join("store")).unwrap();
    assert_eq!(walk_count(&tmp.join("store")), 1, "one artifacts.dat stored");
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let t = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &t)
        } else {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

fn walk_count(d: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(d) else { return 0 };
    rd.flatten().map(|e| if e.path().is_dir() { walk_count(&e.path()) } else { 1 }).sum()
}
