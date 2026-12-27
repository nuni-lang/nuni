//! `programs/compiler`, the front end written in nuni, against the Rust one: both print the same
//! trees and problems, and the same types of the programs without any. `programs/compiler/compare.py`
//! compares more files, damaged too.

use std::collections::HashMap;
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

/// Where the packages of a project are, once it was checked: those that its lock names, in the cache.
fn packages(project: &Path) -> Vec<PathBuf> {
    let cache = match std::env::var_os("XDG_CACHE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cache"),
    };
    let lock = std::fs::read_to_string(project.join("nuni.lock")).unwrap_or_default();
    lock.lines()
        .filter_map(|line| {
            let (name, source) = line.strip_prefix('"')?.split_once('"')?;
            let (_, rev) = source.split_once("rev = \"")?;
            Some(cache.join("nuni/packages").join(name).join(rev.split('"').next()?))
        })
        .collect()
}

/// What `program` prints, and its problems.
fn output(program: &Path, args: &[&str], file: &Path) -> (String, String) {
    let out = Command::new(program).args(args).arg(file).output().unwrap();
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// The front end in nuni, built in a folder of its own named `name`, and that folder.
fn build(name: &str) -> (PathBuf, PathBuf) {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&scratch).unwrap();
    let nuni = scratch.join("compiler");
    let built = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(["build", "-o"])
        .arg(&nuni)
        .current_dir(root().join("programs/compiler"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    (nuni, scratch)
}

/// The lines after each `module NAME`, by that name, sorted: several expressions can stand at one
/// place, in no order that matters.
fn by_module(text: &str) -> HashMap<&str, Vec<&str>> {
    let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut module = "";
    for line in text.lines().filter(|l| !l.is_empty()) {
        match line.strip_prefix("module ") {
            Some(name) if !line.contains(" : ") => module = name,
            _ => found.entry(module).or_default().push(line),
        }
    }
    found.values_mut().for_each(|lines| lines.sort_unstable());
    found
}

/// Every type of every expression in the projects, and in the library as far as they use it.
#[test]
fn the_types_in_nuni_agree_with_these() {
    let (nuni, _) = build("selfhost-types");
    let root = root();
    let mut same = 0;
    for project in ["compiler", "grep", "site", "links", "tally", "watch"] {
        let dir = root.join("programs").join(project);
        let rust = Command::new(env!("CARGO_BIN_EXE_nuni"))
            .args(["dump", "types", "--expressions"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(rust.status.success(), "{project}: {}", String::from_utf8_lossy(&rust.stderr));
        let mut files = sources(&dir.join("src"));
        if dir.join("tests").is_dir() {
            files.extend(sources(&dir.join("tests")));
        }
        files.extend(packages(&dir).iter().flat_map(|package| sources(&package.join("src"))));
        let ours = Command::new(&nuni)
            .args(["types", "--expressions"])
            .arg(root.join("library"))
            .args(files)
            .output()
            .unwrap();
        assert!(ours.status.success(), "{project}: {}", String::from_utf8_lossy(&ours.stderr));
        let (rust, ours) = (String::from_utf8(rust.stdout).unwrap(), String::from_utf8(ours.stdout).unwrap());
        let ours = by_module(&ours);
        for (module, lines) in by_module(&rust) {
            let mine = ours.get(module).unwrap_or_else(|| panic!("{project}: no module {module}"));
            let differ = lines.iter().zip(mine).find(|(a, b)| a != b);
            assert!(differ.is_none() && lines.len() == mine.len(), "{project}, {module}: {differ:?}");
            same += lines.len();
        }
    }
    assert!(same > 60_000, "only {same} types compared");
}

#[test]
fn the_parser_in_nuni_agrees_with_this_one() {
    let (nuni, scratch) = build("selfhost");
    let root = root();
    let rust = Path::new(env!("CARGO_BIN_EXE_nuni"));
    let mut differ = Vec::new();
    let mut dirs: Vec<PathBuf> = ["library", "programs", "tests/run"].iter().map(|dir| root.join(dir)).collect();
    // The packages of `site` too, which a check fetches if they are not there.
    let site = root.join("programs/site");
    assert!(Command::new(rust).arg("check").arg(&site).output().unwrap().status.success());
    dirs.extend(packages(&site).iter().map(|package| package.join("src")));
    for dir in dirs {
        for file in sources(&dir) {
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

/// What is said of the conformance programs of one file, line by line, whatever is wrong with them.
#[test]
fn the_problems_in_nuni_agree_with_these() {
    let (nuni, _) = build("selfhost-problems");
    let root = root();
    let rust = Path::new(env!("CARGO_BIN_EXE_nuni"));
    let library = root.join("library");
    let (mut differ, mut same) = (Vec::new(), 0);
    let programs = sources(&root.join("tests/conformance"));
    for file in programs.iter().filter(|f| !f.components().any(|c| c.as_os_str() == "src")) {
        let (_, ours) = output(&nuni, &["problems", library.to_str().unwrap()], file);
        let (_, rust) = output(rust, &["check", "--message-format", "short"], file);
        let said = |text: &str| -> Vec<String> {
            let mut lines: Vec<String> = text.lines().filter(|l| l.contains(".nuni:")).map(Into::into).collect();
            lines.sort_unstable();
            lines
        };
        if said(&ours) == said(&rust) {
            same += said(&rust).len();
        } else {
            differ.push(format!("{}\n{rust}{ours}", file.display()));
        }
    }
    assert!(differ.is_empty(), "the problems differ: {}", differ.join("\n"));
    assert!(same > 270, "only {same} problems compared");
}
