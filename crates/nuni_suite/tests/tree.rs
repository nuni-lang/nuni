//! The CST in release (plan E4, Invariants), on every tree the parser builds from the
//! conformance tests, the bank and the frozen fuzz corpora: it matches the shape table
//! (`nuni_syntax::shape`; `parse` asserts the same in debug and gate builds), and its walk
//! (`SyntaxTree::walk`) visits every node once, nested and in source order, with token events
//! that reprint the input.
//!
//! The frozen fuzz copy lives in the cache (`$NUNI_CACHE/snapshot/fuzz`, default
//! `~/.cache/nuni`); without it that part skips visibly, and `NUNI_REQUIRE_ORACLE=1` turns the
//! skip into a failure.

use std::path::{Path, PathBuf};

use nuni_base::FileId;
use nuni_syntax::{Event, ParseOptions, SourceText, SyntaxTree, lex, parse, shape};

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

/// The walk's events: `Enter`/`Exit` nest, every node is entered once, nodes come in source
/// order, each token comes once and in order inside the innermost open node, and the tokens'
/// bytes are the input.
fn walk_holds(tree: &SyntaxTree, src: &[u8]) -> Result<(), String> {
    let (mut open, mut entered, mut next_token, mut last_start) = (Vec::new(), 0, 0u32, 0u32);
    let mut text = Vec::with_capacity(src.len());
    for event in tree.walk() {
        match event {
            Event::Enter(id) => {
                let first = tree.node(id).first_token;
                if first < last_start {
                    return Err(format!("node {} enters before the previous one", id.0));
                }
                last_start = first;
                open.push(id);
                entered += 1;
            }
            Event::Exit(id) => {
                if open.pop() != Some(id) {
                    return Err(format!("node {} exits out of order", id.0));
                }
            }
            Event::Token(t) => {
                let inner = tree.node(*open.last().ok_or("a token outside the root")?);
                if t != next_token || !(inner.first_token..inner.end_token).contains(&t) {
                    return Err(format!("token {t} out of order or outside its node"));
                }
                next_token += 1;
                let (s, e) = tree.tokens.range(t);
                text.extend_from_slice(&src[s as usize..e as usize]);
            }
        }
    }
    if !open.is_empty() || entered != tree.nodes.len() || next_token as usize != tree.tokens.len() {
        return Err(format!("{entered} of {} nodes, {next_token} tokens", tree.nodes.len()));
    }
    if text != src {
        return Err("the walk's tokens do not reprint the input".into());
    }
    Ok(())
}

/// Parses `src` under every set of options and returns the first problem.
fn check(src: &[u8]) -> Result<(), String> {
    let src = src.to_vec();
    nuni_base::on_big_stack(move || {
        let text = SourceText::new(src).expect("test inputs are small");
        for (kernel, package) in [(false, false), (false, true), (true, true)] {
            let opts = ParseOptions { kernel, package };
            let (tree, _) = parse(lex(&text, FileId(0)), FileId(0), opts);
            shape::conforms(&tree).map_err(|e| format!("{opts:?}: {e}"))?;
            walk_holds(&tree, text.bytes()).map_err(|e| format!("{opts:?}: walk: {e}"))?;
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

/// The adversarial workloads (nesting past the parser's limit among them) and a `case` of
/// 20,000 branches (S5's shape, which keeps 20,000 open siblings on the walk's stack).
#[test]
fn the_workloads_conform_and_walk() {
    let mut sources: Vec<String> =
        nuni_suite::adversarial::workloads().into_iter().map(|w| w.source).collect();
    let branches: String =
        (0..20_000).map(|i| format!("        {i} ->\n            {i}\n\n")).collect();
    sources.push(format!("module Main exposing (..)\n\n\nf x =\n    case x of\n{branches}"));
    for src in &sources {
        check(src.as_bytes()).unwrap_or_else(|e| panic!("{}: {e}", &src[..60.min(src.len())]));
    }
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
