//! `elmx build` and `elmx run` (`docs/milestones/B1-runs.md`, CLI): output, files and exit
//! codes. Each test works in a directory of its own, over an `ELM_HOME` holding the vendored
//! prelude (`tests/prelude`).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The repository root.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// An `ELM_HOME` whose packages are the vendored prelude. Made once: tests run on threads.
fn elm_home() -> &'static Path {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run-elm-home");
        let versions = home.join("0.19.1");
        std::fs::create_dir_all(&versions).expect("an ELM_HOME");
        let packages = versions.join("packages");
        if !packages.exists() {
            std::os::unix::fs::symlink(repo().join("tests/prelude"), &packages).expect("a link");
        }
        home
    })
}

/// A fresh working directory for test `name`.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a working directory");
    dir
}

/// What a run of elmx did: stdout, stderr and exit code.
struct Ran {
    stdout: String,
    stderr: String,
    code: i32,
}

/// `elmx args` in `dir`, with `env` set.
fn elmx(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let out = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(args)
        .current_dir(dir)
        .env("ELM_HOME", elm_home())
        .env_remove("ELMX_CC")
        .envs(env.iter().copied())
        .output()
        .expect("running elmx");
    Ran {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        code: out.status.code().unwrap_or(-1),
    }
}

/// Program `text` written to `Main.elm` in `dir`.
fn program(dir: &Path, text: &str) {
    std::fs::write(dir.join("Main.elm"), text).expect("writes the program");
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
fn run_prints_main_and_leaves_the_binary_and_its_c_in_dot_elmx() {
    let dir = workdir("hello");
    program(&dir, HELLO);
    let ran = elmx(&dir, &["run", "Main.elm"], &[]);
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str(), ran.code), ("hello\n", "", 0));
    assert_eq!(files(&dir.join(".elmx")), ["Main", "Main.c", "objects"]);
    assert_eq!(files(&dir), [".elmx", "Main.elm"], "nothing staged is left");
}

#[test]
fn build_writes_the_binary_to_its_output_path() {
    let dir = workdir("build-o");
    program(&dir, HELLO);
    std::fs::create_dir(dir.join("bin")).expect("a directory");
    let ran = elmx(&dir, &["build", "-o", "bin/hello", "Main.elm"], &[]);
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str(), ran.code), ("", "", 0));
    assert_eq!(files(&dir.join("bin")), ["hello"]);
    assert_eq!(files(&dir.join(".elmx")), ["Main.c", "objects"]);
    let out = Command::new(dir.join("bin/hello")).output().expect("runs");
    assert_eq!(out.stdout, b"hello\n");
}

#[test]
fn build_defaults_to_dot_elmx_and_the_module_name() {
    let dir = workdir("build-default");
    std::fs::write(dir.join("hello.elm"), HELLO.replace("Main", "Hello")).expect("writes");
    let ran = elmx(&dir, &["build", "hello.elm"], &[]);
    assert_eq!((ran.stderr.as_str(), ran.code), ("", 0));
    assert_eq!(files(&dir.join(".elmx")), ["Hello", "Hello.c", "objects"]);
}

#[test]
fn a_trap_is_the_programs_exit() {
    let dir = workdir("trap");
    let ran = elmx(&dir, &["run", &repo().join("tests/run/trap_todo.elm").to_string_lossy()], &[]);
    assert_eq!((ran.stderr.as_str(), ran.code), ("elmx: trap todo: not yet\n", 12));
}

#[test]
fn errors_in_the_program_exit_1_with_their_diagnostics() {
    let cases = [
        ("types", "main =\n    1 + \"a\"\n", "Main.elm:5:9: error [types 4001]"),
        ("no-main", "x =\n    1\n", "Main.elm:1:1: error [backend 8003]"),
        ("int-main", "main =\n    1\n", "Main.elm:4:1: error [backend 8003]"),
    ];
    for (name, body, want) in cases {
        let dir = workdir(name);
        let exposing = if name == "no-main" { "x" } else { "main" };
        program(&dir, &format!("module Main exposing ({exposing})\n\n\n{body}"));
        let ran = elmx(&dir, &["run", "--message-format=short", "Main.elm"], &[]);
        assert_eq!(ran.code, 1, "{name}: {}", ran.stderr);
        assert!(ran.stderr.contains(want), "{name}: {}", ran.stderr);
        assert!(!dir.join(".elmx").exists(), "{name}: no C for a program with errors");
    }
}

#[test]
fn usage_and_the_c_compiler_exit_2() {
    let dir = workdir("exit-2");
    program(&dir, HELLO);
    for args in [&["build"][..], &["run"], &["run", "-o", "x", "Main.elm"]] {
        let ran = elmx(&dir, args, &[]);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stderr.contains("usage:"), "{args:?}: {}", ran.stderr);
    }
    let ran = elmx(&dir, &["run", "Missing.elm"], &[]);
    assert_eq!(ran.code, 2);
    let ran = elmx(&dir, &["run", "Main.elm"], &[("ELMX_CC", "/nonexistent/cc")]);
    assert_eq!(ran.code, 2);
    assert!(ran.stderr.contains("did not run"), "{}", ran.stderr);
    let ran = elmx(&dir, &["run", "Main.elm"], &[("ELMX_CC", "false")]);
    assert_eq!(ran.code, 2);
    assert!(ran.stderr.contains("failed"), "{}", ran.stderr);
}

/// `run` becomes the program, so a signal that kills it is seen as such: a `$ELMX_CC` wrapper
/// builds the runtime's null-write test, a segmentation fault outside the stack's guard.
#[test]
fn a_signal_ends_run_as_it_ends_the_program() {
    let dir = workdir("signal");
    program(&dir, HELLO);
    let wrapper = dir.join("null-cc");
    std::fs::write(&wrapper, "#!/bin/sh\nexec cc -DELMX_TEST_NULL_WRITE \"$@\"\n").expect("writes");
    let mut permissions = std::fs::metadata(&wrapper).expect("exists").permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
    std::fs::set_permissions(&wrapper, permissions).expect("executable");
    let status = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(["run", "Main.elm"])
        .current_dir(&dir)
        .env("ELM_HOME", elm_home())
        .env("ELMX_CC", &wrapper)
        .status()
        .expect("running elmx");
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&status), Some(11));
}

#[test]
fn timings_add_the_backend_stages_and_cc_to_checks_lines() {
    let dir = workdir("timings");
    program(&dir, HELLO);
    let ran = elmx(&dir, &["build", "Main.elm", "-o", "hello"], &[("ELMX_TIMINGS", "1")]);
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
    let ran = elmx(&dir, &["build", "Main.elm", "-o", "bin"], &[]);
    assert_eq!(ran.code, 2, "{}", ran.stderr);
    assert_eq!(files(&dir), [".elmx", "Main.elm", "bin"]);
    assert_eq!(files(&dir.join(".elmx")), ["Main.c", "objects"]);
}

#[test]
fn a_binary_never_replaces_its_source() {
    // regress: B1-ACC-F2 (`build hello.elm -o hello.elm` replaced the source with the binary)
    let dir = workdir("source-as-output");
    program(&dir, HELLO);
    std::fs::create_dir(dir.join("sub")).expect("a subdirectory");
    for out in ["Main.elm", "./Main.elm", "sub/../Main.elm"] {
        let ran = elmx(&dir, &["build", "Main.elm", "-o", out], &[]);
        assert_eq!(ran.code, 2, "{out}: {}", ran.stderr);
        assert!(ran.stderr.contains("is the program's source"), "{out}: {}", ran.stderr);
        assert_eq!(std::fs::read_to_string(dir.join("Main.elm")).expect("the source"), HELLO);
    }
    assert_eq!(files(&dir), ["Main.elm", "sub"]);
}

#[test]
fn an_output_in_a_missing_directory_is_named_as_such() {
    let dir = workdir("missing-directory");
    program(&dir, HELLO);
    let ran = elmx(&dir, &["build", "Main.elm", "-o", "sub/x/hello"], &[]);
    assert_eq!((ran.code, ran.stderr.as_str()), (2, "elmx: sub/x: no such directory\n"));
    assert_eq!(files(&dir), ["Main.elm"]);
}

#[test]
fn run_passes_arguments_and_the_error_of_a_task() {
    let source = "module Main exposing (main)\n\nimport Console\nimport Env\nimport Task exposing (Task)\n\n\nmain : Task String ()\nmain =\n    Console.print (String.join \"|\" Env.arguments)\n        |> Task.andThen (\\_ -> Task.fail \"no luck\")\n";
    let dir = workdir("arguments");
    program(&dir, source);
    let ran = elmx(&dir, &["run", "Main.elm", "-o", "a b", "é"], &[]);
    assert_eq!(
        (ran.stdout.as_str(), ran.stderr.as_str(), ran.code),
        ("-o|a b|é\n", "no luck\n", 1)
    );
}

#[test]
fn a_release_build_does_the_same() {
    let dir = workdir("release");
    program(&dir, HELLO);
    let built = elmx(&dir, &["build", "--release", "Main.elm"], &[]);
    assert_eq!((built.stderr.as_str(), built.code), ("", 0));
    assert_eq!(files(&dir.join(".elmx")), ["Main", "Main.c"], "it is compiled whole");
    let ran = elmx(&dir, &["run", "--release", "Main.elm"], &[]);
    assert_eq!((ran.stdout.as_str(), ran.stderr.as_str(), ran.code), ("hello\n", "", 0));
}

#[test]
fn an_edit_compiles_again_what_it_changed_and_no_more() {
    let dir = workdir("edit");
    let objects = || files(&dir.join(".elmx/objects"));
    program(&dir, HELLO);
    assert_eq!(elmx(&dir, &["run", "Main.elm"], &[]).stdout, "hello\n");
    let first = objects();
    program(&dir, &HELLO.replace("hello", "goodbye"));
    assert_eq!(elmx(&dir, &["run", "Main.elm"], &[]).stdout, "goodbye\n");
    let second = objects();
    assert!(second.len() > first.len() && first.iter().all(|o| second.contains(o)));
    program(&dir, HELLO);
    assert_eq!(elmx(&dir, &["run", "Main.elm"], &[]).stdout, "hello\n");
    assert_eq!(objects(), second, "both are kept");
}
