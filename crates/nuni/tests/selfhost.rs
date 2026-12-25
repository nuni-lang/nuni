//! `programs/compiler`, the front end written in nuni, against the Rust one: both print the same
//! tokens, trees and problems. `programs/compiler/compare.py` compares more files, damaged too.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The .nuni files under `dir`, sorted.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "nuni") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// What `program` prints, and its problems.
fn output(program: &Path, args: &[&str], file: &Path) -> (String, String) {
    let out = Command::new(program).args(args).arg(file).output().unwrap();
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn the_parser_in_nuni_agrees_with_this_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let rust = Path::new(env!("CARGO_BIN_EXE_nuni"));
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("selfhost");
    std::fs::create_dir_all(&scratch).unwrap();
    let nuni = scratch.join("compiler");
    let built = Command::new(rust)
        .args(["build", "-o"])
        .arg(&nuni)
        .current_dir(root.join("programs/compiler"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let mut differ = Vec::new();
    for dir in ["library", "programs", "tests/run", "tests/prelude"] {
        for file in sources(&root.join(dir)) {
            // Whole, and cut short somewhere, which leaves something open.
            let text = std::fs::read(&file).unwrap();
            let cut = scratch.join("Cut.nuni");
            std::fs::write(&cut, &text[..text.len() * 5 / 8]).unwrap();
            for (part, path) in [("", &file), (", cut", &cut)] {
                if output(rust, &["dump", "cst"], path) != output(&nuni, &["cst"], path) {
                    differ.push(format!("{}{part}", file.display()));
                }
            }
        }
    }
    assert!(differ.is_empty(), "the trees or the problems differ: {differ:#?}");
}
