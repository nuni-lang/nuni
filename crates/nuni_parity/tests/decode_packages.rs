//! The `.elmi`/`artifacts.dat` decoder against its oracle: each package's own `docs.json`.
//!
//! Needs `~/.elm/0.19.1/packages` (or `$ELM_HOME/0.19.1/packages`) with elm/core 1.0.5 and
//! elm/json 1.1.3. Without them the tests skip visibly; `NUNI_REQUIRE_ORACLE=1` turns a skip
//! into a failure.

use std::path::PathBuf;

use nuni_parity::docscheck::{DocsModule, compare_expanded, compare_package};
use nuni_parity::elmbin::{DependencyInterface, read_artifacts_ifaces};

fn package_dir(author: &str, project: &str, version: &str) -> Option<PathBuf> {
    let home = std::env::var_os("ELM_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".elm")))?;
    let dir = home.join("0.19.1/packages").join(author).join(project).join(version);
    if dir.join("artifacts.dat").exists() && dir.join("docs.json").exists() {
        return Some(dir);
    }
    if std::env::var_os("NUNI_REQUIRE_ORACLE").is_some_and(|v| v == "1") {
        panic!("NUNI_REQUIRE_ORACLE=1 but {} is missing", dir.display());
    }
    eprintln!("SKIPPED: {} not found", dir.display());
    None
}

fn load_docs(dir: &std::path::Path) -> Vec<DocsModule> {
    serde_json::from_slice(&std::fs::read(dir.join("docs.json")).expect("docs.json"))
        .expect("docs.json")
}

fn check(author: &str, project: &str, version: &str) {
    let Some(dir) = package_dir(author, project, version) else { return };
    let core_docs = package_dir("elm", "core", "1.0.5").map(|d| load_docs(&d)).unwrap_or_default();
    let bytes = std::fs::read(dir.join("artifacts.dat")).expect("artifacts.dat");
    let (ifaces, _end) = read_artifacts_ifaces(&bytes).expect("decoding artifacts.dat");
    let docs: Vec<DocsModule> =
        serde_json::from_slice(&std::fs::read(dir.join("docs.json")).expect("docs.json"))
            .expect("docs.json");
    let own: Vec<String> = docs.iter().map(|m| m.name.clone()).collect();
    let pkg = format!("{author}/{project}");
    // elm/core and elm/json depend on nothing but elm/core.
    let package_of = |module: &str| -> String {
        if own.iter().any(|m| m == module) { pkg.clone() } else { "elm/core".to_owned() }
    };
    let problems = compare_package(&ifaces, &docs, &package_of);
    assert!(problems.is_empty(), "{pkg}: {} mismatches:\n{}", problems.len(), problems.join("\n"));
    // Gate B's alias-expanded form, against an independent expansion of docs.json types.
    let mut alias_docs: Vec<&DocsModule> = docs.iter().collect();
    if pkg != "elm/core" {
        alias_docs.extend(core_docs.iter());
    }
    let (problems, compared) = compare_expanded(&ifaces, &docs, &alias_docs, &package_of);
    assert!(
        problems.is_empty(),
        "{pkg} expanded: {} mismatches:\n{}",
        problems.len(),
        problems.join("\n")
    );
    assert!(compared > 0, "{pkg}: no expanded types compared");
    // The comparison covered something: every exposed module and its values.
    let values: usize = docs.iter().map(|m| m.values.len()).sum();
    assert!(values > 0, "{pkg}: no values compared");
}

#[test]
fn elm_core_matches_docs() {
    nuni_parity::on_big_stack(|| check("elm", "core", "1.0.5"));
}

#[test]
fn elm_json_matches_docs() {
    nuni_parity::on_big_stack(|| check("elm", "json", "1.1.3"));
}

#[test]
fn truncation_and_corruption_never_panic() {
    nuni_parity::on_big_stack(truncation_and_corruption)
}

fn truncation_and_corruption() {
    let Some(dir) = package_dir("elm", "core", "1.0.5") else { return };
    let bytes = std::fs::read(dir.join("artifacts.dat")).expect("artifacts.dat");
    let (full, end) = read_artifacts_ifaces(&bytes).expect("decoding artifacts.dat");
    assert!(end > 1000 && end < bytes.len(), "interfaces end at {end} of {}", bytes.len());
    // Before the end of the interface map every truncation is an error; after it, decoding
    // is unaffected because the object graph is not read.
    for cut in (0..bytes.len()).step_by(97) {
        let r = read_artifacts_ifaces(&bytes[..cut]);
        if cut < end {
            assert!(r.is_err(), "truncation at {cut} (< {end}) decoded");
        } else {
            assert_eq!(
                r.expect("decodes past the end"),
                (full.clone(), end),
                "truncation at {cut}"
            );
        }
    }
    // Seeded byte flips in the interface prefix: any result is fine except a panic.
    let mut state = 0x5eed_u64;
    for _ in 0..500 {
        state =
            state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let mut copy = bytes[..end].to_vec();
        let at = (state >> 33) as usize % end;
        copy[at] ^= ((state >> 13) as u8) | 1;
        let _ = read_artifacts_ifaces(&copy);
    }
    // Public interfaces dominate elm/core.
    assert!(full.iter().filter(|(_, d)| matches!(d, DependencyInterface::Public(_))).count() >= 17);
}
