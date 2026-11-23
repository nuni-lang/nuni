//! Enforces the architecture plan's crate graph: each crate may depend only on the crates
//! listed here (Components table). Parsed from the manifests with a minimal reader, so the
//! check needs no extra dependency.

use std::collections::BTreeSet;
use std::path::Path;

/// The allowed normal dependencies of each workspace crate, per the architecture plan.
/// External crates are allowed only in `nuni_parity`.
const ALLOWED: &[(&str, &[&str])] = &[
    ("nuni_base", &[]),
    ("nuni_syntax", &["nuni_base"]),
    ("nuni_ir", &["nuni_base"]),
    ("nuni_sema", &["nuni_base", "nuni_syntax", "nuni_ir"]),
    ("nuni_recheck", &["nuni_base", "nuni_ir"]),
    ("nuni_driver", &["nuni_base", "nuni_syntax", "nuni_ir", "nuni_sema"]),
    ("nuni_elm_project", &["nuni_base", "nuni_driver"]),
    (
        "nuni",
        &["nuni_base", "nuni_syntax", "nuni_ir", "nuni_sema", "nuni_driver", "nuni_elm_project"],
    ),
];

/// The names listed under `[dependencies]` in a manifest.
fn dependencies(manifest: &str) -> BTreeSet<String> {
    let mut in_deps = false;
    let mut out = BTreeSet::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if in_deps && !line.is_empty() && !line.starts_with('#') {
            let name = line.split(['.', '=', ' ']).next().unwrap_or_default();
            out.insert(name.to_owned());
        }
    }
    out
}

#[test]
fn crate_graph_matches_architecture() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates dir");
    for (name, allowed) in ALLOWED {
        let manifest = std::fs::read_to_string(crates.join(name).join("Cargo.toml"))
            .unwrap_or_else(|e| panic!("reading {name}/Cargo.toml: {e}"));
        let allowed: BTreeSet<String> = allowed.iter().map(|s| (*s).to_owned()).collect();
        let actual = dependencies(&manifest);
        let forbidden: Vec<_> = actual.difference(&allowed).collect();
        assert!(forbidden.is_empty(), "{name} has forbidden dependencies: {forbidden:?}");
    }
}

#[test]
fn reader_sees_dependencies() {
    let m = "[package]\nname = \"x\"\n\n[dependencies]\nnuni_base.workspace = true\nserde = \"1\"\n\n[lints]\nworkspace = true\n";
    let deps = dependencies(m);
    assert_eq!(deps, ["nuni_base", "serde"].iter().map(|s| (*s).to_owned()).collect());
}
