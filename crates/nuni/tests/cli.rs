//! Snapshot tests of `nuni dump` output. Expected values are written by hand from the token
//! and node layout rules, not produced by the code under test.

use std::process::Command;

fn nuni(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni")).args(args).output().expect("running nuni");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn write(name: &str, text: &str) -> String {
    let p = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&p, text).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn dump_types_of_the_literals_fixture() {
    let f = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity-fixtures/m1-literals/src/Main.elm"
    );
    let (out, _, code) = nuni(&["dump", "types", f]);
    assert_eq!(code, 0);
    assert_eq!(out, "x : number\nf : a -> a\n");
}

#[test]
fn x_equals_one_dumps_as_number() {
    let f = write("x1.elm", "x = 1\n");
    assert_eq!(nuni(&["dump", "types", &f]).0, "x : number\n");
    assert_eq!(
        nuni(&["dump", "types", &f, "--json"]).0,
        "[{\"name\":\"x\",\"type\":\"number\"}]\n"
    );
    assert_eq!(nuni(&["dump", "types", "--json", &f]).0, nuni(&["dump", "types", &f, "--json"]).0);
}

#[test]
fn dump_tokens_and_cst_of_a_small_file() {
    let f = write("small.elm", "x = 1\n");
    let tokens = "LowerName      0..1 \"x\"\nWhitespace     1..2 \" \"\nEquals         2..3 \"=\"\nWhitespace     3..4 \" \"\nInt            4..5 \"1\"\nNewline        5..6 \"\\n\"\n";
    assert_eq!(nuni(&["dump", "tokens", &f]).0, tokens);
    // Nodes own their leading trivia: the literal starts after the token `=` (index 2).
    let cst = "File 0..6\n  ValueDecl 0..5\n    ELiteral 3..5\n  Eof 5..6\n";
    assert_eq!(nuni(&["dump", "cst", &f]).0, cst);
}

#[test]
fn help_documents_every_dump_format() {
    let (out, _, code) = nuni(&["--help"]);
    assert_eq!(code, 0);
    for needle in [
        "dump tokens",
        "dump cst",
        "dump types",
        "first_token",
        "\"name\"",
        "check <dir>",
        "EXIT CODES",
    ] {
        assert!(out.contains(needle), "--help lacks {needle:?}");
    }
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(nuni(&["dump"]).2, 2);
    assert_eq!(nuni(&["dump", "types", "--json"]).2, 2);
    assert_eq!(nuni(&["dump", "types", "a.elm", "b.elm"]).2, 2);
    assert_eq!(nuni(&["check", "/nonexistent/dir"]).2, 2);
}

#[test]
fn check_names_the_file_of_each_diagnostic() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/parity-fixtures/m1-header-only");
    let (stdout, stderr, code) = nuni(&["check", dir]);
    assert_eq!((stdout.as_str(), code), ("Main: rejected (syntax)\n", 1));
    let file = std::path::Path::new(dir).join("src/Main.elm").display().to_string();
    assert!(stderr.starts_with(&format!("{file}:5:1: error [syntax 1001]")), "{stderr}");
}
