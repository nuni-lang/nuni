//! Shape conformance in release (plan E4, Invariants): every tree the parser builds from the
//! conformance tests, the bank and the frozen fuzz corpora matches the shape table
//! (`nuni_syntax::shape`). `parse` asserts the same in debug and gate builds; this test is the
//! release check.
//!
//! The frozen fuzz copy lives in the cache (`$NUNI_CACHE/snapshot/fuzz`, default
//! `~/.cache/nuni`); without it that part skips visibly, and `NUNI_REQUIRE_ORACLE=1` turns the
//! skip into a failure.

use std::path::{Path, PathBuf};

use nuni_base::FileId;
use nuni_syntax::{ParseOptions, SourceText, lex, parse, shape};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files under `dir`, recursively, whose name ends in `suffix` (all if empty).
fn files(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("a directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, suffix, out);
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
}

/// Parses `src` under every set of options and returns the first nonconformance.
fn check(src: &[u8]) -> Result<(), String> {
    let src = src.to_vec();
    nuni_base::on_big_stack(move || {
        let text = SourceText::new(src).expect("test inputs are small");
        for (kernel, package) in [(false, false), (false, true), (true, true)] {
            let opts = ParseOptions { kernel, package };
            let (tree, _) = parse(lex(&text, FileId(0)), FileId(0), opts);
            shape::conforms(&tree).map_err(|e| format!("{opts:?}: {e}"))?;
        }
        Ok(())
    })
}

/// Checks every input, returning the count; fails on the first problem.
fn holds(inputs: &[PathBuf], strip_flag_byte: bool) -> usize {
    let mut problems = Vec::new();
    for path in inputs {
        let bytes = std::fs::read(path).expect("an input");
        let src = if strip_flag_byte { bytes.get(1..).unwrap_or(&[]) } else { &bytes[..] };
        if let Err(e) = check(src) {
            problems.push(format!("{}: {e}", path.display()));
        }
    }
    assert!(problems.is_empty(), "{} problems, first: {:#?}", problems.len(), &problems[..1]);
    inputs.len()
}

#[test]
fn the_frozen_suite_conforms() {
    let mut inputs = Vec::new();
    files(&repo().join("tests/conformance"), ".elm", &mut inputs);
    files(&repo().join("tests/bank"), ".elm", &mut inputs);
    let n = holds(&inputs, false);
    assert!(n > 2_000, "only {n} modules in conformance and the bank");
}

#[test]
fn the_frozen_fuzz_corpora_conform() {
    let manifest = std::fs::read_to_string(repo().join("parity/snapshot.toml")).expect("manifest");
    let hash = manifest
        .lines()
        .find_map(|l| l.strip_prefix("fuzz = "))
        .expect("the manifest names the frozen fuzz copy")
        .trim_matches('"');
    let cache = std::env::var_os("NUNI_CACHE").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".cache/nuni")
    });
    let dir = cache.join("snapshot/fuzz").join(hash);
    if !dir.is_dir() {
        assert!(
            std::env::var_os("NUNI_REQUIRE_ORACLE").is_none(),
            "no frozen fuzz copy at {}",
            dir.display()
        );
        eprintln!("SKIPPED: no frozen fuzz copy at {}", dir.display());
        return;
    }
    // `parse_roundtrip_wellformed`'s inputs start with a flag byte; `analyze_no_panic`'s do not.
    let (mut parse_inputs, mut analyze_inputs) = (Vec::new(), Vec::new());
    files(&dir.join("parse_roundtrip_wellformed"), "", &mut parse_inputs);
    files(&dir.join("analyze_no_panic"), "", &mut analyze_inputs);
    let n = holds(&parse_inputs, true) + holds(&analyze_inputs, false);
    assert!(n > 1_000, "only {n} frozen fuzz inputs");
}
