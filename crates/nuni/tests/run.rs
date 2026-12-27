//! `nuni build` and `nuni run`: output, files and exit
//! codes. Each test works in a directory of its own.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The repository root.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh working directory for test `name`.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a working directory");
    dir
}

/// What a run of nuni did: stdout, stderr and exit code.
struct Ran {
    stdout: String,
    stderr: String,
    code: i32,
}

/// `nuni args` in `dir`, with `env` set.
fn nuni(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(args)
        .current_dir(dir)
        .env_remove("NUNI_CC")
        .envs(env.iter().copied())
        .output()
        .expect("running nuni");
    Ran {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        code: out.status.code().unwrap_or(-1),
    }
}

/// Program `text` written to `Main.nuni` in `dir`.
fn program(dir: &Path, text: &str) {
    std::fs::write(dir.join("Main.nuni"), text).expect("writes the program");
}

const HELLO: &str = "module Main exposing (main)\n\n\nmain : String\nmain =\n    \"hello\"\n";

/// The files in `dir`, sorted.
fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("lists the directory")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn run_prints_main_and_leaves_the_binary_and_its_c_in_dot_nuni() {
    let dir = workdir("hello");
    program(&dir, HELLO);
    let ran = nuni(&dir, &["run", "Main.nuni"], &[]);
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str(), ran.code), ("hello\n", "", 0));
    assert_eq!(files(&dir.join(".nuni")), ["Main", "Main.c", "objects"]);
    assert_eq!(files(&dir), [".nuni", "Main.nuni"], "nothing staged is left");
}

#[test]
fn build_writes_the_binary_to_its_output_path() {
    let dir = workdir("build-o");
    program(&dir, HELLO);
    std::fs::create_dir(dir.join("bin")).expect("a directory");
    let ran = nuni(&dir, &["build", "-o", "bin/hello", "Main.nuni"], &[]);
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str(), ran.code), ("Built bin/hello.\n", "", 0));
    assert_eq!(files(&dir.join("bin")), ["hello"]);
    assert_eq!(files(&dir.join(".nuni")), ["Main.c", "objects"]);
    let out = Command::new(dir.join("bin/hello")).output().expect("runs");
    assert_eq!(out.stdout, b"hello\n");
}

#[test]
fn build_defaults_to_dot_nuni_and_the_module_name() {
    let dir = workdir("build-default");
    std::fs::write(dir.join("hello.nuni"), HELLO.replace("Main", "Hello")).expect("writes");
    let ran = nuni(&dir, &["build", "hello.nuni"], &[]);
    assert_eq!((ran.stderr.as_str(), ran.code), ("", 0));
    assert_eq!(files(&dir.join(".nuni")), ["Hello", "Hello.c", "objects"]);
}

#[test]
fn a_trap_is_the_programs_exit() {
    let dir = workdir("trap");
    let ran = nuni(&dir, &["run", &repo().join("tests/run/trap_todo.nuni").to_string_lossy()], &[]);
    assert_eq!((ran.stderr.as_str(), ran.code), ("nuni: trap todo: not yet\n  in Main.main\n", 12));
}

#[test]
fn a_program_that_stops_names_its_functions() {
    let dir = workdir("where");
    let source = "module Main exposing (main)\n\n\nmain : String\nmain =\n    \
        [ [ 1 ], [] ] |> List.map (größe >> String.fromInt) |> String.concat |> (++) (deep 1 |> String.fromInt)\n\n\n\
        größe : List Int -> Int\ngröße list =\n    List.sum list // List.length list\n\n\n\
        deep : Int -> Int\ndeep n =\n    1 + deep (n + 1)\n";
    for (lists, first, want, code) in [("[ [ 1 ] ]", "deep 1", "nuni: trap stack\n  in Main.deep\n", 20), ("[ [ 1 ], [] ]", "7", "nuni: trap division-by-zero\n  in Main.größe\n  from Main.main\n", 11)] {
        program(&dir, &source.replacen("[ [ 1 ], [] ]", lists, 1).replacen("deep 1", first, 1));
        let ran = nuni(&dir, &["run", "Main.nuni"], &[]);
        assert_eq!((ran.stderr.as_str(), ran.code), (want, code));
    }
    // With all of it copied into one function, that one is told.
    program(&dir, &source.replacen("deep 1", "7", 1));
    let built = nuni(&dir, &["build", "--release", "Main.nuni", "-o", "small"], &[]);
    assert_eq!(built.code, 0, "{}", built.stderr);
    let ran = std::process::Command::new(dir.join("small")).output().unwrap();
    assert!(String::from_utf8_lossy(&ran.stderr).ends_with(" Main.main\n"), "{ran:?}");
}

#[test]
fn errors_in_the_program_exit_1_with_their_diagnostics() {
    let cases = [
        ("types", "main =\n    1 + \"a\"\n", "Main.nuni:5:9: error [types 4001]"),
        ("no-main", "x =\n    1\n", "Main.nuni:1:1: error [backend 8003]"),
        ("int-main", "main =\n    1\n", "Main.nuni:4:1: error [backend 8003]"),
    ];
    for (name, body, want) in cases {
        let dir = workdir(name);
        let exposing = if name == "no-main" { "x" } else { "main" };
        program(&dir, &format!("module Main exposing ({exposing})\n\n\n{body}"));
        let ran = nuni(&dir, &["run", "--message-format=short", "Main.nuni"], &[]);
        assert_eq!(ran.code, 1, "{name}: {}", ran.stderr);
        assert!(ran.stderr.contains(want), "{name}: {}", ran.stderr);
        assert!(!dir.join(".nuni").exists(), "{name}: no C for a program with errors");
    }
}

#[test]
fn usage_and_the_c_compiler_exit_2() {
    let dir = workdir("exit-2");
    program(&dir, HELLO);
    for args in [&["build"][..], &["run"], &["run", "-o", "x", "Main.nuni"]] {
        let ran = nuni(&dir, args, &[]);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stderr.contains("usage:"), "{args:?}: {}", ran.stderr);
    }
    let ran = nuni(&dir, &["run", "Missing.nuni"], &[]);
    assert_eq!(ran.code, 2);
    let ran = nuni(&dir, &["run", "Main.nuni"], &[("NUNI_CC", "/nonexistent/cc")]);
    assert_eq!(ran.code, 2);
    assert!(ran.stderr.contains("did not run"), "{}", ran.stderr);
    let ran = nuni(&dir, &["run", "Main.nuni"], &[("NUNI_CC", "false")]);
    assert_eq!(ran.code, 2);
    assert!(ran.stderr.contains("failed"), "{}", ran.stderr);
}

/// `run` becomes the program, so a signal that kills it is seen as such: a `$NUNI_CC` wrapper
/// builds the runtime's null-write test, a segmentation fault outside the stack's guard.
#[test]
fn a_signal_ends_run_as_it_ends_the_program() {
    let dir = workdir("signal");
    program(&dir, HELLO);
    let wrapper = dir.join("null-cc");
    std::fs::write(&wrapper, "#!/bin/sh\nexec cc -DNUNI_TEST_NULL_WRITE \"$@\"\n").expect("writes");
    let mut permissions = std::fs::metadata(&wrapper).expect("exists").permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
    std::fs::set_permissions(&wrapper, permissions).expect("executable");
    let status = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(["run", "Main.nuni"])
        .current_dir(&dir)
        .env("NUNI_CC", &wrapper)
        .status()
        .expect("running nuni");
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&status), Some(11));
}

#[test]
fn timings_add_the_backend_stages_and_cc_to_checks_lines() {
    let dir = workdir("timings");
    program(&dir, HELLO);
    let ran = nuni(&dir, &["build", "Main.nuni", "-o", "hello"], &[("NUNI_TIMINGS", "1")]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let lines: Vec<&str> = ran.stderr.lines().filter(|l| l.starts_with("timing ")).collect();
    let names: Vec<&str> = lines.iter().map(|l| l.split(' ').nth(1).expect("a name")).collect();
    let frontend = ["load", "parse", "resolve", "analyze", "finish"];
    let backend =
        ["core", "mono", "optimize", "low", "trmc", "perceus", "reuse", "c", "parts", "cc"];
    assert_eq!(names, [&frontend[..], &backend[..], &["output", "total"][..]].concat());
    for l in lines {
        let f: Vec<&str> = l.split(' ').collect();
        assert!(f[2].starts_with("wall=") && f[3].starts_with("busy="), "{l}");
        assert!(f[4].starts_with("threads="), "{l}");
    }
}

#[test]
fn a_binary_that_cannot_be_put_in_place_leaves_nothing_behind() {
    let dir = workdir("unplaced");
    program(&dir, HELLO);
    std::fs::create_dir(dir.join("bin")).expect("a directory in the way");
    let ran = nuni(&dir, &["build", "Main.nuni", "-o", "bin"], &[]);
    assert_eq!(ran.code, 2, "{}", ran.stderr);
    assert_eq!(files(&dir), [".nuni", "Main.nuni", "bin"]);
    assert_eq!(files(&dir.join(".nuni")), ["Main.c", "objects"]);
}

#[test]
fn a_binary_never_replaces_its_source() {
    // regress: B1-ACC-F2 (`build hello.nuni -o hello.nuni` replaced the source with the binary)
    let dir = workdir("source-as-output");
    program(&dir, HELLO);
    std::fs::create_dir(dir.join("sub")).expect("a subdirectory");
    for out in ["Main.nuni", "./Main.nuni", "sub/../Main.nuni"] {
        let ran = nuni(&dir, &["build", "Main.nuni", "-o", out], &[]);
        assert_eq!(ran.code, 2, "{out}: {}", ran.stderr);
        assert!(ran.stderr.contains("is the program's source"), "{out}: {}", ran.stderr);
        assert_eq!(std::fs::read_to_string(dir.join("Main.nuni")).expect("the source"), HELLO);
    }
    assert_eq!(files(&dir), ["Main.nuni", "sub"]);
}

#[test]
fn an_output_in_a_missing_directory_is_named_as_such() {
    let dir = workdir("missing-directory");
    program(&dir, HELLO);
    let ran = nuni(&dir, &["build", "Main.nuni", "-o", "sub/x/hello"], &[]);
    assert_eq!((ran.code, ran.stderr.as_str()), (2, "nuni: sub/x: no such directory\n"));
    assert_eq!(files(&dir), ["Main.nuni"]);
}

#[test]
fn run_passes_arguments_and_the_error_of_a_task() {
    let source = "module Main exposing (main)\n\nimport Console\nimport Env\nimport Task exposing (Task)\n\n\nmain : Task String ()\nmain =\n    Console.print (String.join \"|\" Env.arguments)\n        |> Task.andThen (\\_ -> Task.fail \"no luck\")\n";
    let dir = workdir("arguments");
    program(&dir, source);
    let ran = nuni(&dir, &["run", "Main.nuni", "-o", "a b", "é"], &[]);
    assert_eq!(
        (ran.stdout.as_str(), ran.stderr.as_str(), ran.code),
        ("-o|a b|é\n", "no luck\n", 1)
    );
}

#[test]
fn a_release_build_does_the_same() {
    let dir = workdir("release");
    program(&dir, HELLO);
    let built = nuni(&dir, &["build", "--release", "Main.nuni"], &[]);
    assert_eq!((built.stderr.as_str(), built.code), ("", 0));
    assert_eq!(files(&dir.join(".nuni")), ["Main", "Main.c"], "it is compiled whole");
    let ran = nuni(&dir, &["run", "--release", "Main.nuni"], &[]);
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str(), ran.code), ("hello\n", "", 0));
}

#[test]
fn an_edit_compiles_again_what_it_changed_and_no_more() {
    let dir = workdir("edit");
    let objects = || files(&dir.join(".nuni/objects"));
    program(&dir, HELLO);
    assert_eq!(nuni(&dir, &["run", "Main.nuni"], &[]).stdout, "hello\n");
    let first = objects();
    program(&dir, &HELLO.replace("hello", "goodbye"));
    assert_eq!(nuni(&dir, &["run", "Main.nuni"], &[]).stdout, "goodbye\n");
    let second = objects();
    assert!(second.len() > first.len() && first.iter().all(|o| second.contains(o)));
    program(&dir, HELLO);
    assert_eq!(nuni(&dir, &["run", "Main.nuni"], &[]).stdout, "hello\n");
    assert_eq!(objects(), second, "both are kept");
}
