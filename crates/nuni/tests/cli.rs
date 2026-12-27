//! Snapshot tests of `nuni dump` output. Expected values are written by hand from the token
//! and node layout rules, not produced by the code under test.

use std::process::Command;

/// `nuni` with `args`, its problems on a line each.
fn nuni(args: &[&str]) -> (String, String, i32) {
    match args {
        [command @ ("check" | "build" | "run"), rest @ ..] => {
            nuni_as_is(&[&[*command, "--message-format", "short"], rest].concat())
        }
        _ => nuni_as_is(args),
    }
}

fn nuni_as_is(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(args)
        // A trace exported in the caller's shell would change stderr.
        .env_remove("NUNI_TIMINGS")
        .output()
        .expect("running nuni");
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
    let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/literals/src/Main.nuni");
    let (out, _, code) = nuni(&["dump", "types", f]);
    assert_eq!(code, 0);
    assert_eq!(out, "x : Num a => a\nf : a -> a\n");
}

#[test]
fn x_equals_one_dumps_as_number() {
    let f = write("x1.nuni", "x = 1\n");
    assert_eq!(nuni(&["dump", "types", &f]).0, "x : Num a => a\n");
    assert_eq!(
        nuni(&["dump", "types", &f, "--json"]).0,
        "[{\"name\":\"x\",\"type\":\"Num a => a\"}]\n"
    );
    assert_eq!(nuni(&["dump", "types", "--json", &f]).0, nuni(&["dump", "types", &f, "--json"]).0);
}

#[test]
fn dump_types_of_every_expression() {
    // Outer first; the end is exclusive; variables named per line.
    let f = write("exprs.nuni", "f y =\n    [ y, y ]\n");
    let (out, err, code) = nuni(&["dump", "types", "--expressions", &f]);
    assert_eq!((out.as_str(), code), ("2:5-2:13 List a\n2:7-2:8 a\n2:10-2:11 a\n", 0), "{err}");
    assert_eq!(
        nuni(&["dump", "types", &f, "--json", "--expressions"]).0,
        "[{\"start\":{\"line\":2,\"col\":5},\"end\":{\"line\":2,\"col\":13},\"type\":\"List a\"},\
         {\"start\":{\"line\":2,\"col\":7},\"end\":{\"line\":2,\"col\":8},\"type\":\"a\"},\
         {\"start\":{\"line\":2,\"col\":10},\"end\":{\"line\":2,\"col\":11},\"type\":\"a\"}]\n"
    );
    // Only `dump types` takes it.
    assert_eq!(nuni(&["dump", "cst", "--expressions", &f]).2, 2);
}

#[test]
fn dump_tokens_and_cst_of_a_small_file() {
    let f = write("small.nuni", "x = 1\n");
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
        "--expressions",
        "first_token",
        "\"name\"",
        "nuni check",
        "EXIT CODES",
    ] {
        assert!(out.contains(needle), "--help lacks {needle:?}");
    }
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(nuni(&["dump"]).2, 2);
    assert_eq!(nuni(&["dump", "types", "--json"]).2, 2);
    assert_eq!(nuni(&["dump", "types", "a.nuni", "b.nuni"]).2, 2);
    assert_eq!(nuni(&["check", "/nonexistent/dir"]).2, 2);
}

#[test]
fn dump_usage_errors_say_what_was_wrong() {
    // regress: M4-ACC-R4 (a bad flag printed only the usage text)
    for (args, reason) in [
        (&["dump", "types", "a.nuni", "--bogus"][..], "dump types: unknown option \"--bogus\""),
        (&["dump", "cst", "--json", "a.nuni", "--json"], "dump cst: --json given twice"),
        (
            &["dump", "tokens", "a.nuni", "--expressions"],
            "dump tokens: unknown option \"--expressions\"",
        ),
        (&["dump", "types", "a.nuni", "b.nuni"], "dump types: one file only (also got \"b.nuni\")"),
        (&["dump", "types", "--json"], "dump types: which file?"),
    ] {
        let (_, stderr, code) = nuni(args);
        assert_eq!(code, 2, "{args:?}");
        assert!(stderr.starts_with(reason), "{args:?}: {stderr}");
    }
}

#[test]
fn check_names_the_file_of_each_diagnostic() {
    // As it is named from here.
    let dir = "../../tests/fixtures/header-only";
    let (stdout, stderr, code) = nuni(&["check", dir]);
    assert_eq!((stdout.as_str(), code), ("Main: rejected (syntax)\n", 1));
    let file = std::path::Path::new(dir).join("src/Main.nuni").display().to_string();
    assert!(stderr.starts_with(&format!("{file}:5:1: error [syntax 1001]")), "{stderr}");
}

/// Every node kind but `InfixDecl` (kernel packages only; `cst_shapes` covers it), by name.
const KINDS: &[&str] = &[
    "File",
    "ModuleHeader",
    "ModuleName",
    "Exposing",
    "ExposeAll",
    "ExposedName",
    "ExposedOperator",
    "Import",
    "ImportAlias",
    "Annotation",
    "ValueDecl",
    "TypeAlias",
    "CustomType",
    "Variant",
    "PVar",
    "PAnything",
    "PLiteral",
    "PCtor",
    "PUnit",
    "PParen",
    "PTuple",
    "PList",
    "PCons",
    "PAs",
    "PRecord",
    "ELiteral",
    "EVar",
    "ELambda",
    "ECall",
    "EParen",
    "ENegate",
    "EBinOps",
    "EOperatorRef",
    "EAccess",
    "EAccessor",
    "EList",
    "ETuple",
    "EUnit",
    "ERecord",
    "ERecordUpdate",
    "EIf",
    "ECase",
    "ELet",
    "Operator",
    "EField",
    "CaseBranch",
    "LetDestructure",
    "TVar",
    "TCon",
    "TArrow",
    "TParen",
    "TUnit",
    "TTuple",
    "TRecord",
    "TField",
    "Error",
    "Missing",
    "Eof",
];

#[test]
fn dump_cst_shows_every_node_kind() {
    // The `Error` (a stray `)`) and the `Missing` (no body) are errors, as intended.
    let everything = "module Main exposing (..)\n\
        \n\
        import A.B as C exposing (Maybe(..), (+), x)\n\
        \n\
        \n\
        type alias R a = { a | f : (a), g : ( Int, () ) }\n\
        \n\
        \n\
        type T = A Int | B\n\
        \n\
        \n\
        f : a -> a\n\
        f _ (x :: xs as l) (A 1) () (y) ( a, b ) [] { r } =\n\
        \x20   let\n\
        \x20       ( u, v ) = t\n\
        \x20       w = (+)\n\
        \x20   in\n\
        \x20   case -x of\n\
        \x20       _ -> if r.a then \\z -> f (z) .b else [ { o | g = () } , { h = (1, 2) } ] ++ g y\n\
        \n\
        \n\
        e = )\n\
        \n\
        \n\
        m =\n";
    let f = write("every-kind.nuni", everything);
    let (out, err, code) = nuni(&["dump", "cst", &f]);
    assert_eq!(code, 0, "{err}");
    let seen: std::collections::BTreeSet<&str> =
        out.lines().filter_map(|l| l.split_whitespace().next()).collect();
    let missing: Vec<&&str> = KINDS.iter().filter(|k| !seen.contains(**k)).collect();
    assert!(missing.is_empty(), "kinds not dumped: {missing:?}\n{out}");
}

/// An application in a scratch directory: `Main` imports `Missing` and `Json.Decode`.
fn app_dir(name: &str) -> String {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("nuni.toml"), "[project]\nname = \"app\"\n").unwrap();
    let main = "module Main exposing (..)\n\nimport Missing\nimport Json.Decode\n\n\nx =\n    1\n";
    std::fs::write(dir.join("src/Main.nuni"), main).unwrap();
    dir.to_string_lossy().into_owned()
}

#[test]
fn check_defaults_to_main() {
    // An error only the `main` checks find: rejected by default, accepted through Patterns.
    let dir = app_dir("main-default-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.nuni"),
        "module Main exposing (..)\n\n\nmain =\n    ()\n",
    )
    .unwrap();
    let (out, err, code) = nuni(&["check", &dir]);
    assert_eq!((out.as_str(), code), ("Main: rejected (main)\n", 1), "{err}");
    assert!(err.contains("[main 6001]"), "{err}");
    assert_eq!(nuni(&["check", &dir, "--through", "patterns"]).0, "Main: ok\n");
    assert!(nuni(&["--help"]).0.contains("or main (the default"));
}

#[test]
fn a_mismatch_names_the_types_that_differ() {
    // The message was built after unification had linked the two
    // sides, so a pair of private structures printed one merged type twice.
    let dir = app_dir("mismatch-message-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.nuni"),
        "module Main exposing (..)\n\n\na : List Int -> Int\na _ =\n    0\n\n\nb =\n    a [ \"s\" ]\n\n\nk : List Int\nk =\n    []\n\n\nappend : List x -> List x -> List x\nappend p _ =\n    p\n\n\nj =\n    append k [ \"x\" ]\n\n\nc : List String\nc =\n    [ 1.5 ]\n",
    )
    .unwrap();
    let (_, err, code) = nuni(&["check", &dir]);
    assert_eq!(code, 1, "{err}");
    let messages: Vec<&str> =
        err.lines().filter_map(|l| l.split_once("[types 4001]: ").map(|(_, m)| m)).collect();
    assert_eq!(
        messages,
        [
            "found `String` where `Int` is expected",
            "found `String` where `Int` is expected",
            "found `Float` where `String` is expected",
        ],
        "{err}"
    );
}

/// The messages of `check` on a project whose `Main` is `src`, each from its `line:column`.
fn check_messages(name: &str, src: &str) -> Vec<String> {
    let dir = app_dir(name);
    std::fs::write(std::path::Path::new(&dir).join("src/Main.nuni"), src).unwrap();
    let (_, err, code) = nuni(&["check", &dir]);
    assert_eq!(code, 1, "{err}");
    err.lines().filter_map(|l| l.split_once("Main.nuni:").map(|(_, m)| m.to_owned())).collect()
}

#[test]
fn a_superclass_cycle_is_named_at_its_first_class() {
    let messages = check_messages(
        "superclass-cycle-app",
        "module Main exposing (..)\n\n\nclass D a => C a where\n    c : a -> Int\n\n\nclass C a => D a where\n    d : a -> Int\n",
    );
    assert_eq!(
        messages,
        ["4:14: error [names 3047]: the class `C` is its own superclass, through `D`"]
    );
}

/// What is wrong in a `do` is said of its lines, never of the `andThen` they become.
#[test]
fn a_do_is_spoken_of_as_it_is_written() {
    let head = "module Main exposing (..)\n\nimport Task exposing (Task)\n\n\n";
    let said = |name: &str, lines: &str| {
        let dir = app_dir(name);
        let src = format!("{head}a : Task String Int\na =\n    do\n{lines}");
        std::fs::write(std::path::Path::new(&dir).join("src/Main.nuni"), src).unwrap();
        let (_, err, code) = nuni_as_is(&["check", &dir]);
        assert_eq!(code, 1, "{err}");
        assert!(!err.contains("andThen") && err.contains("1 error in 1 module"), "{err}");
        err
    };
    for (name, lines, wanted) in [
        ("do-unnamed", "        Task.succeed 1\n        Task.succeed 2\n", "with `_ <- …`"),
        ("do-result", "        x <- Ok 1\n        Task.succeed x\n", "`Task.fromResult` makes"),
        ("do-error", "        x <- Task.fail 'x'\n        Task.succeed x\n", "`Task.mapError` changes"),
        ("do-value", "        x <- Task.succeed 1\n        x\n", "But the annotation says it is:"),
        ("do-last", "        x <- Task.succeed 1\n", "The last line of a `do` is its value"),
        ("do-equals", "        x = 1\n        Task.succeed x\n", "stands under a `let`"),
    ] {
        let err = said(name, lines);
        assert!(err.contains(wanted), "{name}: {err}");
    }
}

#[test]
fn check_through_a_phase() {
    // regress: 6988ec8
    let dir = app_dir("through-app");
    // The default is `main`; the missing import is an Imports error there, and through Names.
    let (out, err, code) = nuni(&["check", &dir]);
    assert_eq!((out.as_str(), code), ("Main: rejected (imports)\n", 1), "{err}");
    assert!(err.contains("[imports 2001]"), "{err}");
    assert_eq!(nuni(&["check", &dir, "--through", "types"]).0, out);
    assert_eq!(nuni(&["check", &dir, "--through", "names"]).0, out);
    // Through Syntax, imports decide nothing.
    let (out, err, code) = nuni(&["check", &dir, "--through", "syntax"]);
    assert_eq!((out.as_str(), err.as_str(), code), ("Main: ok\n", "", 0));
    // An unknown phase is a usage error.
    let (_, err, code) = nuni(&["check", &dir, "--through", "typos"]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown phase") && err.contains("the phases are syntax,"), "{err}");
    assert_eq!(nuni(&["check", &dir, "--through"]).2, 2);
}

#[test]
fn check_reports_every_error_of_a_file_with_a_syntax_error() {
    // A syntax error, a type error and an unknown name, each in its own item:
    // all three are reported, and the syntax error still decides the verdict.
    let dir = app_dir("s3-app");
    let main = "module Main exposing (..)\n\n\na =\n    1 +\n\n\nb : ()\nb =\n    \"s\"\n\n\nc =\n    undefinedName\n";
    std::fs::write(std::path::Path::new(&dir).join("src/Main.nuni"), main).unwrap();
    let (out, err, code) = nuni(&["check", &dir]);
    assert_eq!((out.as_str(), code), ("Main: rejected (syntax)\n", 1), "{err}");
    let kinds: Vec<&str> = err.lines().map(|l| l.split(": ").nth(1).unwrap_or_default()).collect();
    assert_eq!(kinds, ["error [syntax 1001]", "error [types 4001]", "error [names 3001]"], "{err}");
}

/// An application whose `Main` is `main`, and which uses the package in `packages/broken`: its
/// module imports one that nobody has.
fn app_with_a_broken_package(name: &str, main: &str) -> String {
    let dir = app_dir(name);
    let root = std::path::Path::new(&dir);
    std::fs::create_dir_all(root.join("packages/broken/src")).unwrap();
    for (path, text) in [
        ("src/Main.nuni", main),
        (
            "nuni.toml",
            "[project]\nname = \"app\"\n\n[dependencies]\n\"me/broken\" = { path = \"packages/broken\" }\n",
        ),
        ("packages/broken/nuni.toml", "[project]\nname = \"me/broken\"\nexposed = [\"Broken\"]\n"),
        (
            "packages/broken/src/Broken.nuni",
            "module Broken exposing (..)\n\nimport Nowhere\n\n\nstub =\n    0\n",
        ),
    ] {
        std::fs::write(root.join(path), text).unwrap();
    }
    dir
}

#[test]
fn check_lists_a_rejected_dependency() {
    let dir = app_with_a_broken_package(
        "dependency-app",
        "module Main exposing (..)\n\nimport Broken\n\n\nx =\n    1\n",
    );
    let (stdout, stderr, code) = nuni(&["check", &dir]);
    assert_eq!(
        stdout, "Main: blocked\ndependency me/broken Broken: rejected (imports)\n",
        "{stderr}"
    );
    // The blocked module says why, at its import of the failed one, which is in a file one can open.
    let note = format!(
        "{dir}/src/Main.nuni:3:8: note [imports 2006]: `Broken` has problems, so this module is not checked\n"
    );
    assert!(stderr.contains(&note), "{stderr}");
    let error = format!("{dir}/packages/broken/src/Broken.nuni:3:8: error [imports 2001]");
    assert!(stderr.contains(&error), "{stderr}");
    assert_eq!(code, 1);
}

#[test]
fn check_notes_an_import_cycle_and_what_it_blocks() {
    let dir = app_dir("cycle-app");
    let src = std::path::Path::new(&dir).join("src");
    for (name, import) in [("Main", "A"), ("A", "B"), ("B", "A")] {
        let text = format!("module {name} exposing (..)\n\nimport {import}\n\n\nx =\n    1\n");
        std::fs::write(src.join(format!("{name}.nuni")), text).unwrap();
    }
    let (out, err, code) = nuni(&["check", &dir]);
    assert_eq!(
        (out.as_str(), code),
        ("A: import cycle\nB: import cycle\nMain: blocked\n", 1),
        "{err}"
    );
    let cycle =
        |next| format!("this import is part of an import cycle of 2 modules, through `{next}`");
    let path = |m: &str| src.join(format!("{m}.nuni")).display().to_string();
    assert_eq!(
        err,
        format!(
            "{}:3:8: note [imports 2005]: {}\n{}:3:8: note [imports 2005]: {}\n\
             {}:3:8: note [imports 2006]: `A` has problems, so this module is not checked\n",
            path("A"),
            cycle("B"),
            path("B"),
            cycle("A"),
            path("Main")
        )
    );
}

#[test]
fn a_problem_is_shown_with_its_source_and_a_way_out() {
    let f = write(
        "Slip.nuni",
        "module Slip exposing (main)\n\n\nmain =\n    greet { name = \"Ann\" }\n\n\ngreet user =\n    \"Hé \" ++ user.nme\n",
    );
    let (out, err, code) = nuni_as_is(&["check", &f]);
    let dashes =
        "-".repeat(80_usize.saturating_sub("-- TYPE MISMATCH  :5:11".len() + f.len()).max(2));
    let want = format!(
        "-- TYPE MISMATCH {dashes} {f}:5:11\n\nThe argument of `greet` has the wrong type:\n\n\
         5|     greet {{ name = \"Ann\" }}\n             ^^^^^^^^^^^^^^^^\n\nIt is:\n\n    {{ name : String }}\n\n\
         But `greet` needs:\n\n    {{ a | nme : String }}\n\n\
         Hint: the field `nme` is missing. Is `name` a slip for it?\n\n1 error in 1 module.\n"
    );
    assert_eq!((out.as_str(), err.as_str(), code), ("", want.as_str(), 1));

    let (out, err, code) = nuni_as_is(&["check", "--message-format=json", &f]);
    assert_eq!((err.as_str(), code, out.lines().count()), ("", 1, 1));
    let place = "\"start\":{\"byte\":47,\"line\":5,\"column\":11},\"end\":{\"byte\":63,\"line\":5,\"column\":27}";
    assert!(out.contains(place), "{out}");
    assert!(out.contains("\"message\":\"the field `nme` is missing\""), "{out}");
}

#[test]
fn an_unknown_name_offers_those_like_it() {
    for (wrong, right) in [
        ("lenght [ 1 ]", "`List.length` or `String.length`"),
        ("List.lenght [ 1 ]", "`List.length`"),
        ("map identity [ 1 ]", "`List.map`"),
        ("Strng.length \"\"", "`String.length`"),
        ("mian", "`main`"),
    ] {
        let f = write(
            "Unknown.nuni",
            &format!("module Unknown exposing (main)\n\n\nmain =\n    {wrong}\n"),
        );
        let mut command = Command::new(env!("CARGO_BIN_EXE_nuni"));
        // nuni's own core library.
        let out = command.args(["check", &f]).output().expect("running nuni");
        let err = String::from_utf8_lossy(&out.stderr).replace('\n', " ");
        assert!(err.contains("Did you mean ") && err.contains(right), "{wrong}: {err}");
    }
}

/// An app with a module of its own, a package and a test.
fn whole_app(name: &str) -> String {
    let dir = app_dir(name);
    let root = std::path::Path::new(&dir);
    for (path, text) in [
        ("nuni.toml", "[project]\nname = \"app\"\n\n[dependencies]\n\"me/loud\" = { path = \"packages/loud\" }\n"),
        ("packages/loud/nuni.toml", "[project]\nname = \"me/loud\"\nexposed = [\"Loud\"]\n"),
        ("packages/loud/src/Loud.nuni", "module Loud exposing (loud)\n\n\nloud : String -> String\nloud text =\n    text ++ \"!\"\n"),
        ("src/Store.nuni", "module Store exposing (names)\n\n\nnames : List String\nnames =\n    [ \"a\", \"b\" ]\n"),
        ("src/Main.nuni", "module Main exposing (main)\n\nimport Console\nimport Loud\nimport Store\nimport Task exposing (Task)\n\n\n\
            main : Task String ()\nmain =\n    Task.forEach (\\name -> Console.print (Loud.loud name)) Store.names\n"),
        ("tests/StoreTest.nuni", "module StoreTest exposing (two)\n\nimport Expect\nimport Store\nimport Test exposing (Test)\n\n\n\
            two : Test\ntwo =\n    Test.test \"two\" (\\_ -> Expect.equal 2 (List.length Store.names))\n"),
    ] {
        std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        std::fs::write(root.join(path), text).unwrap();
    }
    dir
}

#[test]
fn dump_types_of_a_project_has_every_module() {
    let app = whole_app("dump-whole-app");
    let (out, err, code) = nuni(&["dump", "types", &app]);
    assert_eq!((err.as_str(), code), ("", 0));
    // Its own, one of a package and one of the library.
    for module in ["Store", "Loud", "List"] {
        assert_eq!(out.lines().filter(|l| *l == format!("module {module}")).count(), 1, "{module}");
    }
    assert!(out.contains("\nmain : Task String ()\n"), "{out}");
    assert_eq!(nuni(&["dump", "types", &app, "--json"]).2, 2);
    // Problems go where a file's do.
    let dir = app_with_a_broken_package(
        "dump-app",
        "module Main exposing (..)\n\nx : Int\nx =\n    \"text\"\n",
    );
    let (out, err, code) = nuni(&["dump", "types", &dir]);
    assert!(out.contains("module Main\n") && err.starts_with("Main:5:5") && code == 0, "{out}{err}");
}

#[test]
fn check_finds_the_project_around_it() {
    let app = whole_app("found-app");
    let (out, err, code) = nuni_as_is(&["check", &format!("{app}/src/Store.nuni")]);
    assert_eq!((out.as_str(), err.as_str(), code), ("No errors in 3 modules.\n", "", 0));
    let (out, err, code) = nuni(&["check", &app]);
    assert_eq!((out.as_str(), err.as_str(), code), ("Main: ok\nStore: ok\nStoreTest: ok\n", "", 0));
}

#[test]
fn a_directory_stands_for_its_project() {
    let app = whole_app("directory-app");
    let (out, err, code) = nuni(&["test", &app]);
    assert!(out.starts_with("1 test passed") && code == 0, "{out}{err}");
    let (out, err, code) = nuni(&["run", &app]);
    assert_eq!((out.as_str(), err.as_str(), code), ("a!\nb!\n", "", 0));
    let (_, err, code) = nuni(&["run", concat!(env!("CARGO_MANIFEST_DIR"), "/src")]);
    assert!(err.contains("no project in ") && code != 0, "{err}");
}

/// What a package or the library gains takes no name away: the module nearest to the program is meant.
#[test]
fn a_module_comes_before_one_of_a_package_and_that_before_one_of_the_library() {
    let app = whole_app("nearest-app");
    let root = std::path::Path::new(&app);
    let write = |path: &str, text: &str| std::fs::write(root.join(path), text).unwrap();
    write("packages/loud/nuni.toml", "[project]\nname = \"me/loud\"\nexposed = [\"Loud\", \"Store\", \"Random\"]\n");
    write("packages/loud/src/Store.nuni", "module Store exposing (names)\n\n\nnames : Int\nnames =\n    5\n");
    write("packages/loud/src/Random.nuni", "module Random exposing (dice)\n\n\ndice : String\ndice =\n    \"4\"\n");
    write(
        "src/Main.nuni",
        "module Main exposing (main)\n\nimport Random\nimport Store\n\n\nmain : String\nmain =\n    String.concat (Random.dice :: Store.names)\n",
    );
    let (out, err, code) = nuni(&["run", &app]);
    assert_eq!((out.trim_end(), code), ("4ab", 0), "{err}");
}

/// Only tests see a package for them, so for the rest the library's module of that name is the one.
#[test]
fn a_package_for_tests_hides_nothing_of_the_library() {
    let app = whole_app("test-package-app");
    let root = std::path::Path::new(&app);
    let write = |path: &str, text: &str| std::fs::write(root.join(path), text).unwrap();
    write("packages/loud/nuni.toml", "[project]\nname = \"me/loud\"\nexposed = [\"Loud\", \"Dict\"]\n");
    write("packages/loud/src/Dict.nuni", "module Dict exposing (size)\n\n\nsize : String\nsize =\n    \"5\"\n");
    write("src/Main.nuni", "module Main exposing (main)\n\nimport Dict\n\n\nmain : String\nmain =\n    String.fromInt (Dict.size Dict.empty)\n");
    let manifest = std::fs::read_to_string(root.join("nuni.toml")).unwrap();
    let (out, _, code) = nuni(&["run", &app]);
    assert_eq!(code, 1, "{out}");
    write("nuni.toml", &manifest.replace("[dependencies]", "[dev-dependencies]"));
    let (out, err, code) = nuni(&["run", &app]);
    assert_eq!((out.trim_end(), code), ("0", 0), "{err}");
}

/// The largest program here, which is measured by hand: a change of the library must not leave it behind.
#[test]
fn the_large_benchmark_is_right() {
    let (out, err, code) = nuni(&["check", concat!(env!("CARGO_MANIFEST_DIR"), "/../../bench/compiler/nuni")]);
    assert_eq!((err.as_str(), code), ("", 0), "{out}");
}

#[test]
fn check_hides_a_dependency_only_a_broken_module_reaches() {
    let dir = app_with_a_broken_package(
        "hidden-dependency-app",
        "module Main exposing (..)\n\nimport Broken\n\n\nx =\n    1 +\n",
    );
    let (stdout, stderr, code) = nuni(&["check", &dir]);
    assert_eq!(stdout, "Main: rejected (syntax)\n", "{stderr}");
    assert_eq!(code, 1);
}

#[test]
fn a_module_named_as_one_of_the_core_library_is_the_projects_own() {
    let _ = std::fs::remove_dir_all(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("own-names-app"),
    );
    let dir = app_dir("own-names-app");
    let at = |path: &str| std::path::Path::new(&dir).join(path);
    // `Time` of the library uses its own `Date`, and the module that runs the tests needs no `Task`.
    std::fs::write(at("src/Main.nuni"), "module Main exposing (main)\n\nimport Date\nimport Task\nimport Time\n\n\n\
        main : String\nmain =\n    Date.today ++ Task.name ++ Debug.toString (Time.fromIso \"10:00\" == Nothing)\n").unwrap();
    std::fs::write(at("src/Date.nuni"), "module Date exposing (today)\n\n\ntoday : String\ntoday =\n    \"now \"\n").unwrap();
    std::fs::write(at("src/Task.nuni"), "module Task exposing (name)\n\n\nname : String\nname =\n    \"todo \"\n").unwrap();
    std::fs::create_dir_all(at("tests")).unwrap();
    std::fs::write(at("tests/OwnTest.nuni"), "module OwnTest exposing (own)\n\nimport Date\nimport Expect\nimport Test exposing (Test)\n\n\n\
        own : Test\nown =\n    Test.test \"own\" (\\_ -> Expect.equal \"now \" Date.today)\n").unwrap();
    let (out, err, code) = nuni(&["run", &dir]);
    assert_eq!((out.trim_end(), code), ("now todo False", 0), "{err}");
    let (out, err, code) = nuni(&["test", &dir]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn check_takes_its_option_on_either_side_and_says_what_is_wrong() {
    let dir = app_dir("args-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.nuni"),
        "module Main exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    for args in [
        vec!["check", "--through", "syntax", &dir],
        vec!["check", &dir, "--through=syntax"],
        vec!["check", &dir, "--through", "syntax"],
        vec!["check", "--jobs", "1", &dir, "--through=syntax"],
        vec!["check", &dir, "--jobs=3", "--through", "syntax"],
    ] {
        assert_eq!(nuni(&args).0, "Main: ok\n", "{args:?}");
    }
    for (args, says) in [
        (vec!["check", &dir, "--through"], "needs a phase"),
        (vec!["check", &dir, "extra"], "one directory or file only"),
        (vec!["check", &dir, "--fast"], "unknown option"),
        (vec!["check", &dir, "-j", "2"], "unknown option \"-j\""),
        (vec!["check", &dir, "--through=syntax", "--through", "names"], "twice"),
        (vec!["check", &dir, "--jobs"], "needs a number of threads"),
        (vec!["check", &dir, "--jobs", "0"], "at least 1"),
        (vec!["check", &dir, "--jobs=many"], "at least 1"),
        (vec!["check", &dir, "--jobs=2", "--jobs", "3"], "--jobs given twice"),
        (vec!["frob"], "unknown command \"frob\""),
        (vec!["dump", "ast", "x.nuni"], "dump: expected tokens, cst or types"),
    ] {
        let (_, err, code) = nuni(&args);
        assert!(code == 2 && err.contains(says), "{args:?}: {err}");
    }
}

#[test]
fn version_names_the_build() {
    let (out, _, code) = nuni(&["--version"]);
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    assert_eq!((out, code), (format!("nuni {} ({build})\n", env!("CARGO_PKG_VERSION")), 0));
}

/// Linux grants no more address space at once than a machine has memory, which a limit stands for here.
#[test]
fn a_machine_with_little_memory_is_enough() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("little-memory");
    std::fs::create_dir_all(&dir).unwrap();
    let program = dir.join("Main.nuni");
    std::fs::write(&program, "module Main exposing (main)\n\nimport Console\n\nmain =\n    Console.print \"small\"\n").unwrap();
    let out = Command::new("sh")
        .args(["-c", "ulimit -v 3000000; exec \"$0\" run \"$1\"", env!("CARGO_BIN_EXE_nuni")])
        .arg(&program)
        .output()
        .expect("running nuni");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "small\n", "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn every_thread_count_prints_the_same_bytes() {
    // I8 at the CLI: the output is identical at every thread count, stdout and
    // stderr. Several modules, errors in two of them.
    let dir = app_dir("jobs-app");
    let src = std::path::Path::new(&dir).join("src");
    std::fs::write(
        src.join("Main.nuni"),
        "module Main exposing (..)\n\nimport A\nimport B\nimport C\n\n\nmain_ =\n    A.a + B.b + C.c\n",
    )
    .unwrap();
    std::fs::write(src.join("A.nuni"), "module A exposing (a)\n\n\na =\n    1\n").unwrap();
    std::fs::write(src.join("B.nuni"), "module B exposing (b)\n\n\nb =\n    \"x\" + 1\n").unwrap();
    std::fs::write(src.join("C.nuni"), "module C exposing (c)\n\nimport A\n\n\nc =\n    A.nope\n")
        .unwrap();
    let default = nuni(&["check", &dir]);
    assert_eq!(default.2, 1, "{default:?}");
    for jobs in ["1", "2", "4"] {
        assert_eq!(nuni(&["check", &dir, "--jobs", jobs]), default, "--jobs {jobs}");
    }
    for _ in 0..4 {
        assert_eq!(nuni(&["check", &dir]), default, "a repeated run");
    }
}

#[test]
fn timings_name_every_phase_in_order() {
    let dir = app_dir("timings-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.nuni"),
        "module Main exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nuni"))
        .args(["check", "--message-format=short", &dir])
        .env("NUNI_TIMINGS", "1")
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    let names: Vec<&str> =
        err.lines().filter_map(|l| l.strip_prefix("timing ")?.split(' ').next()).collect();
    assert_eq!(names, ["load", "parse", "resolve", "analyze", "finish", "output", "total"]);
    for l in err.lines().filter(|l| l.starts_with("timing ")) {
        let f: Vec<&str> = l.split(' ').collect();
        assert!(
            f[2].starts_with("wall=") && f[3].starts_with("busy=") && f[4].starts_with("threads="),
            "{l}"
        );
    }
    // Off by default.
    let (_, quiet, _) = nuni(&["check", &dir]);
    assert!(!quiet.contains("timing "), "{quiet}");
}

#[test]
fn a_reader_that_goes_away_ends_output_not_the_exit_code() {
    // regress: M6-ACC-F1 (`nuni check DIR | head -1` panicked on the broken pipe, exit 101)
    let dir = app_dir("pipe-app");
    let src = std::path::Path::new(&dir).join("src");
    std::fs::write(
        src.join("Main.nuni"),
        "module Main exposing (..)\n\nimport Bad\n\n\nx =\n    1\n",
    )
    .unwrap();
    std::fs::write(src.join("Bad.nuni"), "module Bad exposing (y)\n\n\ny =\n    \"s\" + 1\n")
        .unwrap();
    for stream in ["stdout", "stderr"] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_nuni"));
        cmd.args(["check", "--message-format=short", &dir]).env_remove("NUNI_TIMINGS");
        if stream == "stdout" {
            cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        } else {
            cmd.stderr(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
        }
        let mut child = cmd.spawn().unwrap();
        // Close the reading end before nuni writes: every write meets a broken pipe.
        drop(child.stdout.take());
        drop(child.stderr.take());
        let status = child.wait().unwrap();
        assert_eq!(status.code(), Some(1), "{stream} closed: the check still decides the code");
    }
}

#[test]
fn output_that_cannot_be_written_is_an_error() {
    // regress: M6-ACC-F2 (output to a full disk was dropped silently with exit 0)
    let Ok(full) = std::fs::OpenOptions::new().write(true).open("/dev/full") else {
        eprintln!("skipped: no /dev/full");
        return;
    };
    let out =
        Command::new(env!("CARGO_BIN_EXE_nuni")).arg("--version").stdout(full).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("writing to stdout failed"), "{out:?}");
}
