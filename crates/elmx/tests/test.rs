//! `elmx test`: what it runs, what it says of tests that fail, and what of those that end the
//! program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SHAPES: &str = r#"module Shapes exposing (area)


area : Int -> Int
area side =
    side * side
"#;

const SHAPES_TEST: &str = r#"module ShapesTest exposing (endings, squares)

import Console
import Expect
import Process
import Shapes
import Task
import Test exposing (Test, describe, task, test)


squares : Test
squares =
    describe "squares"
        [ test "of two" (\_ -> Shapes.area 2 |> Expect.equal 4)
        , test "of three" (\_ -> Shapes.area 3 |> Expect.equal 6)
        , task "printed" (Console.print "a square" |> Task.map (\_ -> Expect.pass))
        , task "failing" (Task.fail "no square" |> Task.map (\_ -> Expect.pass))
        ]


endings : Test
endings =
    describe "endings"
        [ test "todo" (\_ -> Debug.todo "later")
        , test "deep" (\_ -> deep 1 |> Expect.equal 2)
        , test "exit" (\_ -> Process.exit 3)
        , test "after them" (\_ -> Expect.pass)
        ]


deep : Int -> Int
deep n =
    modBy 7 (n + deep (n + 1))
"#;

/// A project with these files.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let json = r#"{"type":"application","source-directories":["src"],"elm-version":"0.19.1",
        "dependencies":{"direct":{"elm/core":"1.0.5"},"indirect":{}},
        "test-dependencies":{"direct":{},"indirect":{}}}"#;
    for (path, text) in files.iter().chain(&[("elm.json", json)]) {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn elmx(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let output =
        Command::new(env!("CARGO_BIN_EXE_elmx")).args(args).current_dir(dir).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (output.status.code().unwrap(), text(output.stdout), text(output.stderr))
}

#[test]
fn every_test_runs_whatever_the_one_before_did() {
    let dir = project("all", &[("src/Shapes.elm", SHAPES), ("tests/ShapesTest.elm", SHAPES_TEST)]);
    let (code, out, err) = elmx(&dir, &["test"]);
    assert_eq!(code, 1, "{err}");
    let failure =
        "↓ ShapesTest\n↓ squares\n✗ of three\n\n    9\n    ╷\n    │ Expect.equal\n    ╵\n    6\n\n";
    assert!(out.contains(failure), "{out}");
    for part in [
        "✗ failing\n\n    The task failed with\n\n    \"no square\"\n",
        "✗ todo\n\n    It reached a `Debug.todo`, shown above.\n",
        "✗ deep\n\n    It ran out of stack: a recursion is too deep.\n",
        "✗ exit\n\n    It ended the program with exit code 3.\n",
        "\n5 of 8 tests failed, in ",
    ] {
        assert!(out.contains(part), "{part}\n--- not in\n{out}");
    }
    // What a test prints is no result.
    assert!(err.contains("a square\n") && err.contains("later\n"), "{err}");
    assert!(!out.contains("of two") && !out.contains("after them"), "{out}");
}

#[test]
fn some_tests_and_their_results_for_machines() {
    let other = "module Deep.OtherTest exposing (one)\n\nimport Expect\nimport Test exposing (Test, test)\n\n\n\
                 one : Test\none =\n    test \"one\" (\\_ -> Expect.pass)\n";
    let dir = project(
        "some",
        &[
            ("src/Shapes.elm", SHAPES),
            ("tests/ShapesTest.elm", SHAPES_TEST),
            ("tests/Deep/OtherTest.elm", other),
        ],
    );
    let (code, out, err) = elmx(&dir, &["test", "tests/Deep"]);
    assert!(code == 0 && out.starts_with("1 test passed in "), "{out}{err}");
    let (code, out, err) =
        elmx(&dir, &["test", "--filter", "squares of t", "--message-format", "json"]);
    assert_eq!(code, 1, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], r#"{"test":["ShapesTest","squares","of two"],"passed":true}"#);
    assert!(lines[1].starts_with(
        r#"{"test":["ShapesTest","squares","of three"],"passed":false,"message":"9\n"#
    ));
    assert!(lines[2].starts_with(r#"{"passed":1,"failed":1,"milliseconds":"#), "{out}");
    assert_eq!(elmx(&dir, &["test", "--filter", "nothing"]).0, 1);
    assert_eq!(elmx(&dir, &["test", "src/Shapes.elm", "--unknown"]).0, 2);
    let (code, _, err) = elmx(&dir, &["test", "elm.json"]);
    assert!(code == 2 && err.contains("elm.json is no module of the project"), "{err}");
    assert_eq!(elmx(&dir, &["check"]).1, "No errors in 3 modules.\n");
}

#[test]
fn a_test_nobody_would_run_is_an_error() {
    let hidden = "module HiddenTest exposing (one)\n\nimport Expect\nimport Test exposing (Test, describe, test)\n\n\n\
                  one : Test\none =\n    describe \"one\" [ used ]\n\n\nused : Test\nused =\n    test \"used\" (\\_ -> Expect.pass)\n\n\n\
                  lost : Test\nlost =\n    test \"lost\" (\\_ -> Expect.pass)\n";
    let dir = project("hidden", &[("src/Shapes.elm", SHAPES), ("tests/HiddenTest.elm", hidden)]);
    let (code, _, err) = elmx(&dir, &["test"]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "test: HiddenTest.lost is a test its module does not expose, so it would never run\n"
    );
}

#[test]
fn programs_do_not_see_what_tests_are_written_with() {
    let shapes = SHAPES.replace("\n\n\narea :", "\n\nimport Test\n\n\narea :");
    let test = "module ATest exposing (one)\n\nimport Expect\nimport Test exposing (Test, test)\n\n\n\
                one : Test\none =\n    test \"one\" (\\_ -> Expect.pass)\n";
    let dir = project("apart", &[("src/Shapes.elm", &shapes), ("tests/ATest.elm", test)]);
    let (code, _, err) = elmx(&dir, &["check"]);
    assert!(code == 1 && err.contains("src/Shapes.elm:3:8"), "{err}");
}
