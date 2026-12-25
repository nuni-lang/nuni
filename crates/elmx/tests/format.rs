//! The formatter's two streams, file selection and exit status.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn format(dir: &Path, args: &[&str], input: &str) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .arg("format")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn standard_input() {
    let dir = scratch("stdin");
    let input = "x=[1,2]";
    let expected = "x = [ 1, 2 ]\n";
    assert_eq!(format(&dir, &["-"], input), (0, expected.into(), String::new()));
    assert_eq!(format(&dir, &["-", "--check"], input), (1, "-\n".into(), String::new()));
    assert_eq!(format(&dir, &["--check", "-"], expected), (0, String::new(), String::new()));
    let (code, out, err) = format(&dir, &["-"], "x =");
    assert_eq!((code, out), (1, String::new()));
    assert!(err.contains("SYNTAX ERROR") && err.contains("<stdin>:1:"), "{err}");
    for args in [&["-", "file"][..], &["--check", "--check"], &["--unknown"], &[]] {
        assert_eq!(format(&dir, args, "").0, 2);
    }
}

#[test]
fn nearest_project_and_non_hidden_sources() {
    let dir = scratch("project");
    fs::write(
        dir.join("elm.json"),
        r#"{"type":"application","source-directories":["one","two","tests"]}"#,
    )
    .unwrap();
    let selected = ["one/A.elm", "two/nested/B.elm", "tests/C.elm"];
    let skipped = ["two/.cache/X.elm", "two/.hidden.elm", "two/a.txt", "unused/Z.elm"];
    for path in selected.into_iter().chain(skipped) {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "x=1").unwrap();
    }
    let (code, out, err) = format(&dir, &["--check"], "");
    assert_eq!(code, 1, "{err}");
    assert_eq!(out, "one/A.elm\ntests/C.elm\ntwo/nested/B.elm\n");
    fs::write(dir.join("elm.json"), r#"{"type":"application","source-directories":["one","two"]}"#)
        .unwrap();
    assert_eq!(format(&dir.join("two/nested"), &[], "").0, 0);
    for path in selected {
        assert_eq!(fs::read_to_string(dir.join(path)).unwrap(), "x = 1\n");
    }
    for path in skipped {
        assert_eq!(fs::read_to_string(dir.join(path)).unwrap(), "x=1");
    }
    assert_eq!(format(&dir, &["--check"], "").0, 0);
}

#[test]
fn a_syntax_error_does_not_stop_the_batch() {
    let dir = scratch("batch");
    fs::write(dir.join("Bad.elm"), "bad = [").unwrap();
    fs::write(dir.join("Good.elm"), "good=1").unwrap();
    let (code, out, err) = format(&dir, &[".", "--check"], "");
    assert_eq!(code, 1);
    assert_eq!(out, "./Good.elm\n");
    assert!(err.contains("Bad.elm:1:"), "{err}");
    assert_eq!(fs::read_to_string(dir.join("Good.elm")).unwrap(), "good=1");
    assert_eq!(format(&dir, &["Bad.elm", "Good.elm"], "").0, 1);
    assert_eq!(fs::read_to_string(dir.join("Bad.elm")).unwrap(), "bad = [");
    assert_eq!(fs::read_to_string(dir.join("Good.elm")).unwrap(), "good = 1\n");
}

#[test]
fn a_kernel_package_uses_src_and_accepts_infix() {
    let dir = scratch("kernel");
    fs::write(dir.join("elm.json"), r#"{"type":"package","name":"elm/core"}"#).unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();
    let file = dir.join("src/List.elm");
    fs::write(&file, "infix right 5 (::)=cons\ncons x xs=xs").unwrap();
    assert_eq!(format(&dir, &[], "").0, 0);
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "infix right 5 (::) = cons\n\n\ncons x xs = xs\n"
    );
}
