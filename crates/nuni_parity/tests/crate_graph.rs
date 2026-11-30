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
    ("nuni_canon", &["nuni_base", "nuni_syntax", "nuni_ir"]),
    // Inference sees no syntax (owner, M5).
    ("nuni_types", &["nuni_base", "nuni_ir"]),
    ("nuni_recheck", &["nuni_base", "nuni_ir"]),
    ("nuni_driver", &["nuni_base", "nuni_syntax", "nuni_ir", "nuni_canon", "nuni_types"]),
    ("nuni_elm_project", &["nuni_base", "nuni_syntax", "nuni_driver"]),
    // std-only; never `nuni_elm_project` (it outlives the harness).
    ("nuni_suite", &["nuni_base", "nuni_syntax", "nuni_ir", "nuni_driver", "nuni_recheck"]),
    ("nuni", &["nuni_base", "nuni_syntax", "nuni_ir", "nuni_driver", "nuni_elm_project"]),
];

/// The `nuni_parity` crate may use external crates and every workspace crate.
const UNCHECKED: &[&str] = &["nuni_parity"];

/// The names of normal, build and target-specific dependencies in a manifest (every
/// `…dependencies` section and `[…dependencies.<name>]` table, but not dev-dependencies).
fn dependencies(manifest: &str) -> BTreeSet<String> {
    read_dependencies(manifest, false)
}

/// The crates a manifest names in its dev-dependencies (either form).
fn dev_dependencies(manifest: &str) -> BTreeSet<String> {
    read_dependencies(manifest, true)
}

fn read_dependencies(manifest: &str, dev: bool) -> BTreeSet<String> {
    let mut in_deps = false;
    let mut out = BTreeSet::new();
    for line in manifest.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let header = header.trim();
            let wanted = header.contains("dev-dependencies") == dev;
            in_deps = wanted && header.ends_with("dependencies");
            // `[dependencies.foo]` or `[target.'cfg(x)'.dependencies.foo]` names one crate.
            if wanted
                && let Some((section, name)) = header.rsplit_once('.')
                && section.ends_with("dependencies")
            {
                out.insert(name.trim_matches(['"', '\'']).to_owned());
            }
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
    let mut seen = BTreeSet::new();
    for entry in std::fs::read_dir(crates).expect("reading crates/") {
        let dir = entry.expect("dir entry").path();
        let Some(name) = dir.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if !dir.join("Cargo.toml").exists() || UNCHECKED.contains(&name.as_str()) {
            continue;
        }
        let allowed = ALLOWED
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("crate {name} is not in the architecture's crate table"))
            .1;
        let manifest = std::fs::read_to_string(dir.join("Cargo.toml"))
            .unwrap_or_else(|e| panic!("reading {name}/Cargo.toml: {e}"));
        let allowed: BTreeSet<String> = allowed.iter().map(|s| (*s).to_owned()).collect();
        let actual = dependencies(&manifest);
        let forbidden: Vec<_> = actual.difference(&allowed).collect();
        assert!(forbidden.is_empty(), "{name} has forbidden dependencies: {forbidden:?}");
        seen.insert(name);
    }
    assert_eq!(seen.len(), ALLOWED.len(), "crates in ALLOWED but missing on disk");
}

#[test]
fn reader_sees_dependencies() {
    let m = "[package]\nname = \"x\"\n\n[dependencies]\nnuni_base.workspace = true\nserde = \"1\"\n\n[lints]\nworkspace = true\n";
    let deps = dependencies(m);
    assert_eq!(deps, ["nuni_base", "serde"].iter().map(|s| (*s).to_owned()).collect());
}

#[test]
fn reader_sees_every_dependency_form_but_dev() {
    let m = "[dependencies.alpha]\nversion = \"1\"\n\n[build-dependencies]\nbeta = \"1\"\n\n[target.'cfg(unix)'.dependencies]\ngamma = \"1\"\n\n[dev-dependencies]\ndelta = \"1\"\n";
    let deps = dependencies(m);
    assert_eq!(deps, ["alpha", "beta", "gamma"].iter().map(|s| (*s).to_owned()).collect());
    assert_eq!(dev_dependencies(m), ["delta".to_owned()].into_iter().collect());
}

#[test]
fn types_tests_need_neither_syntax_nor_canonicalization() {
    // Plan E2: the pipeline tests go through the driver's `Session`, so `nuni_types` tests
    // itself against its own inputs only.
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates dir");
    let manifest = std::fs::read_to_string(crates.join("nuni_types/Cargo.toml")).expect("manifest");
    let dev = dev_dependencies(&manifest);
    for forbidden in ["nuni_syntax", "nuni_canon", "nuni_driver"] {
        assert!(!dev.contains(forbidden), "nuni_types dev-depends on {forbidden}");
    }
}
