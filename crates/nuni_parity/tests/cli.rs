//! The command line's exit codes: 1 is reserved for a real mismatch, so a command that could
//! not run exits 2.

use std::process::Command;

fn exit_code(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni_parity"))
        .args(args)
        .env("NUNI_CACHE", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("run nuni_parity");
    (out.status.code().expect("an exit code"), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn commands_that_cannot_run_exit_2() {
    let missing = format!("{}/no-such-project", env!("CARGO_TARGET_TMPDIR"));
    let empty = format!("{}/empty-conformance", env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(&empty).unwrap();
    for args in [
        vec![],
        vec!["run"],
        vec!["run", "--project"],
        vec!["run", "--project", &missing],
        vec!["run", "--project", &missing, "--through", "bogus"],
        vec!["decode", &missing],
        vec!["conformance", &missing],
        vec!["conformance", &empty],
    ] {
        let (code, stderr) = exit_code(&args);
        assert_eq!(code, 2, "{args:?}: {stderr}");
    }
}

#[test]
fn an_unknown_phase_lists_the_phases() {
    let (_, stderr) = exit_code(&["run", "--project", ".", "--through", "bogus"]);
    assert!(stderr.contains("syntax, imports, names, types, patterns, main"), "{stderr}");
}
