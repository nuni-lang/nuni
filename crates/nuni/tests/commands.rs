//! A project from its first day: `new`, `run`, `check --fix`, `doc`, `explain`, `bench`, `--watch`.

use std::fs;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What `nuni` with `args` in `dir` writes, and its exit status.
fn nuni(dir: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("nuni runs");
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (text(&out.stdout), text(&out.stderr), out.status.code())
}

/// A new project of `nuni new`.
fn project(name: &str) -> PathBuf {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dir = tmp.join(format!("commands-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (_, err, code) = nuni(tmp, &["new", &dir.to_string_lossy()]);
    assert_eq!(code, Some(0), "{err}");
    dir
}

#[test]
fn a_new_project_runs_and_passes_its_tests() {
    let dir = project("new");
    assert_eq!(nuni(&dir, &["run"]), ("Hello!\n".into(), String::new(), Some(0)));
    // From any directory in it, what follows `--` is the program's.
    let (out, err, code) = nuni(&dir.join("src"), &["run", "--", "Ada", "--release"]);
    assert_eq!((out.as_str(), code), ("Hello, Ada and --release!\n", Some(0)), "{err}");
    assert!(dir.join(".nuni/Main").exists() && !dir.join("src/.nuni").exists());
    let (out, err, code) = nuni(&dir, &["test"]);
    assert_eq!(code, Some(0), "{out}{err}");
    let (out, err, code) = nuni(&dir, &["format", "--check"]);
    assert_eq!(code, Some(0), "{out}{err}");
    // Nothing that is there is written over.
    assert_eq!(nuni(&dir, &["new", "."]).2, Some(2));
    let readme = fs::read(dir.join("README.md")).unwrap();
    assert_eq!(nuni(&dir, &["build", "-o", "README.md"]).2, Some(2));
    assert_eq!(fs::read(dir.join("README.md")).unwrap(), readme);
}

/// `run` and `test` give a program the project's `.env`; one that is built takes none.
#[test]
fn a_project_has_its_env() {
    let dir = project("env");
    let main = "module Main exposing (main, set)\n\nimport Env\n\n\nset : List (Maybe String)\nset =\n    \
                List.map Env.get [ \"NUNI_A\", \"NUNI_B\" ]\n\n\nmain : String\nmain =\n    Debug.toString set\n";
    fs::write(dir.join("src/Main.nuni"), main).unwrap();
    let test = "module MainTest exposing (env)\n\nimport Expect\nimport Main\nimport Test exposing (Test, test)\n\n\n\
                env : Test\nenv =\n    test \"env\" (\\_ -> Main.set |> Expect.equal [ Just \"a\", Just \"two words\" ])\n";
    fs::write(dir.join("tests/MainTest.nuni"), test).unwrap();
    let none = "[Nothing,Nothing]\n";
    let both = "[Just \"a\",Just \"two words\"]\n";
    assert_eq!(nuni(&dir, &["run"]).0, none);
    fs::write(dir.join(".env"), "NUNI_A=a\nNUNI_B=\"two words\"\n").unwrap();
    assert_eq!(nuni(&dir, &["run"]).0, both);
    assert_eq!(nuni(&dir.join("src"), &["run"]).0, both);
    let (out, err, code) = nuni(&dir, &["test"]);
    assert_eq!(code, Some(0), "{out}{err}");
    let ran = |command: &mut Command| {
        let out = command.current_dir(&dir).env("NUNI_A", "").output().expect("it runs");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    // What the environment has counts, empty or not.
    let real = ran(Command::new(env!("CARGO_BIN_EXE_nuni")).arg("run"));
    assert_eq!(real, "[Just \"\",Just \"two words\"]\n");
    assert_eq!(ran(&mut Command::new(dir.join(".nuni/Main"))), "[Just \"\",Nothing]\n");
    // What is wrong is said without what is there, which may be secret.
    fs::write(dir.join(".env"), "NUNI_A=a\nsecret\n").unwrap();
    for command in ["run", "test"] {
        let (_, err, code) = nuni(&dir, &[command]);
        assert_eq!(code, Some(2));
        assert!(err.contains(".env:2: expected NAME=value") && !err.contains("secret"), "{err}");
    }
}

#[test]
fn check_fixes_what_has_one_way_out() {
    let dir = project("fix");
    let main = dir.join("src/Main.nuni");
    let test = dir.join("tests/MainTest.nuni");
    let (program, tests) = (fs::read_to_string(&main).unwrap(), fs::read_to_string(&test).unwrap());
    fs::write(&main, program.replace("String.join", "String.jon")).unwrap();
    fs::write(&test, tests.replacen("Expect.equal", "Expect.equl", 1)).unwrap();
    assert_eq!(nuni(&dir, &["check"]).2, Some(1));
    let (out, err, code) = nuni(&dir, &["check", "--fix"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(fs::read_to_string(&main).unwrap(), program);
    assert_eq!(fs::read_to_string(&test).unwrap(), tests);
    // Where nothing is sure nothing is written.
    let wrong = program.replace("\"Hello!\"", "12");
    fs::write(&main, &wrong).unwrap();
    assert_eq!(nuni(&dir, &["check", "--fix"]).2, Some(1));
    assert_eq!(fs::read_to_string(&main).unwrap(), wrong);
}

#[test]
fn check_says_what_is_not_used_and_removes_it() {
    let dir = project("unused");
    let main = dir.join("src/Main.nuni");
    fs::remove_file(dir.join("tests/MainTest.nuni")).unwrap();
    let program = |imports: &str, exposed: &str| {
        format!("module Main exposing (main)\n\n{imports}import Set exposing ({exposed})\n\n\n{BODY}")
    };
    const BODY: &str = "main : String\nmain =\n    String.fromInt (Set.size few)\n\n\nfew : Set Int\nfew =\n    Set.fromList [ 1 ]\n";
    let imports = "import Dict exposing (Dict)\nimport Path exposing (..) -- why\n";
    fs::write(&main, program(imports, "Set, member, insert")).unwrap();
    let (out, err, code) = nuni(&dir, &["check", "--message-format=short"]);
    assert_eq!(code, Some(0), "it is no error: {out}{err}");
    let said: Vec<_> = (out.lines().chain(err.lines())).filter(|l| l.contains("warning")).collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].contains("Main.nuni:3:1: warning [names 3048]") && said[0].contains("`Dict`"), "{said:?}");
    assert!(said[1].contains(":4:1:") && said[2].contains(":5:27:"), "{said:?}");
    let (out, err, code) = nuni(&dir, &["check", "--fix"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(fs::read_to_string(&main).unwrap(), program("-- why\n", "Set"));
    assert!(!nuni(&dir, &["check"]).0.contains("--fix"));
    // Comments in a list stay, whatever goes.
    for (before, after) in [
        ("(insert, member, Set)", "(Set)"),
        ("(insert -- one, two\n    , Set -- three\n    , member {- four, {- five -} -}\n    , remove -- six\n    )", "(-- one, two\n    Set -- three\n     {- four, {- five -} -}\n     -- six\n    )"),
        ("( Set\n    -- all, of these\n    , insert\n    , size\n    )", "( Set\n    -- all, of these\n    )"),
    ] {
        fs::write(&main, program("", "HERE").replace("(HERE)", before)).unwrap();
        let (out, err, code) = nuni(&dir, &["check", "--fix"]);
        assert_eq!(code, Some(0), "{out}{err}");
        assert_eq!(fs::read_to_string(&main).unwrap(), program("", "HERE").replace("(HERE)", after));
        assert_eq!(nuni(&dir, &["check"]).2, Some(0));
    }
    // Also one before what is still used, and one between a list and its word.
    let few = |imports: &str| format!("module Main exposing (main)\n\n{imports}\n\n\nmain : String\nmain =\n    String.fromInt (Set.size (fromList [ 1 ]))\n");
    fs::write(&main, few("import Set exposing -- why\n    ( Set )").replace("(from", "(Set.from")).unwrap();
    assert_eq!(nuni(&dir, &["check", "--fix"]).2, Some(0));
    let fixed = fs::read_to_string(&main).unwrap();
    assert!(fixed.contains("import Set  -- why\n") && nuni(&dir, &["check"]).2 == Some(0), "{fixed}");
    fs::write(&main, few("import Set exposing (Set -- all\n    , insert, fromList\n    )")).unwrap();
    assert_eq!(nuni(&dir, &["check", "--fix"]).2, Some(0));
    let fixed = fs::read_to_string(&main).unwrap();
    assert!(fixed.contains("fromList\n") && nuni(&dir, &["check"]).2 == Some(0), "{fixed}");
    // With an error, only that is said.
    fs::write(&main, program(imports, "Set").replace("few)", "fe)")).unwrap();
    let (out, err, code) = nuni(&dir, &["check", "--message-format=short"]);
    assert_eq!((code, format!("{out}{err}").contains("warning")), (Some(1), false));
}

#[test]
fn a_mismatch_tells_types_of_one_name_apart() {
    let dir = project("apart");
    let main = "module Main exposing (main)\n\nimport Archive\nimport Console\nimport File\n\n\nfirst : File.Error -> String\n\
                first =\n    Archive.errorToString\n\n\nmain =\n    Console.print (first File.NotFound)\n";
    std::fs::write(dir.join("src/Main.nuni"), main).expect("a module");
    let (out, err, code) = nuni(&dir, &["check"]);
    assert_eq!(code, Some(1), "{out}{err}");
    let said = out + &err;
    assert!(said.contains("File.Error") && said.contains("Archive.Error"), "{said}");
}

#[test]
fn the_library_has_nothing_unused() {
    for package in ["core", "test"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library").join(package);
        let (out, err, code) = nuni(&dir, &["check", "--message-format=short"]);
        assert_eq!(code, Some(0), "{err}");
        let unused: Vec<_> = out.lines().filter(|l| l.contains("warning")).collect();
        assert!(unused.is_empty(), "{unused:?}");
    }
}

#[test]
fn doc_tells_of_the_project_and_the_library() {
    let dir = project("doc");
    let (out, _, code) = nuni(&dir, &["doc"]);
    assert_eq!(code, Some(0));
    assert!(
        out.starts_with("Main\n") && out.contains("\nTask ") && out.contains("\nExpect "),
        "{out}"
    );
    let (out, _, _) = nuni(&dir, &["doc", "Main"]);
    assert!(out.contains("    greeting : List String -> String\n"), "{out}");
    let (out, _, _) = nuni(&dir, &["doc", "List.filterMap"]);
    assert!(out.starts_with("-- List\nfilterMap : (a -> Maybe b) -> List a -> List b\n"), "{out}");
    // The constructors of an opaque type are nobody's business.
    let (out, _, _) = nuni(&dir, &["doc", "Instant.Instant"]);
    assert!(out.starts_with("-- Instant\ntype Instant\n\n"), "{out}");
    let (_, err, code) = nuni(&dir, &["doc", "filterMpa"]);
    assert!(err.contains("Did you mean `filterMap`?") && code == Some(1), "{err}");
    // Where there is no project, what tests are written with is there as well.
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (out, _, code) = nuni(nowhere, &["doc", "Expect"]);
    assert!(out.starts_with("module Expect\n") && code == Some(0), "{out}");
}

#[test]
fn explain_finds_a_page_by_code_and_title() {
    let here = Path::new(".");
    let (page, _, code) = nuni(here, &["explain", "4001"]);
    assert!(page.starts_with("TYPE MISMATCH (4001)\n") && code == Some(0), "{page}");
    assert_eq!(nuni(here, &["explain", "type", "mismatch"]).0, page);
    // One that shares a page, by name or in a range.
    assert!(nuni(here, &["explain", "3008"]).0.starts_with("UNKNOWN NAME"));
    assert!(nuni(here, &["explain", "9004"]).0.starts_with("LIMIT"));
    assert_eq!(nuni(here, &["explain", "1234"]).2, Some(1));
}

#[test]
fn bench_measures_what_benchmarks_expose() {
    let dir = project("bench");
    fs::create_dir(dir.join("benchmarks")).unwrap();
    let source = r#"module SumBenchmark exposing (sums)

import Benchmark exposing (Benchmark, benchmark, describe)


sums : Benchmark
sums =
    describe "sums"
        [ benchmark "short" (\_ -> List.sum (List.range 1 10))
        , benchmark "long" (\_ -> List.sum (List.range 1 100000))
        ]
"#;
    fs::write(dir.join("benchmarks/SumBenchmark.nuni"), source).unwrap();
    let (out, err, code) = nuni(&dir, &["bench"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.starts_with("SumBenchmark > sums\n  short ") && out.contains("\n  long "), "{out}");
    let (out, _, _) = nuni(&dir, &["bench", "--filter", "long", "--message-format", "json"]);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with(r#"{"names":["SumBenchmark","sums","long"],"calls":"#), "{out}");
    assert_eq!(nuni(&dir, &["bench", "--filter", "nothing"]).2, Some(1));
}

#[test]
fn watch_runs_again_after_a_change() {
    let dir = project("watch");
    let mut child = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(["run", "--watch"])
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("nuni runs");
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    let main = dir.join("src/Main.nuni");
    let program = fs::read_to_string(&main).unwrap();
    fs::write(&main, program.replace("Hello!", "Hello again!")).unwrap();
    let second = lines.next().unwrap().unwrap();
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!((first.as_str(), second.as_str()), ("Hello!", "Hello again!"));
}
