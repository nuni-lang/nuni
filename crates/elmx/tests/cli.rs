//! Snapshot tests of `elmx dump` output. Expected values are written by hand from the token
//! and node layout rules, not produced by the code under test.

use std::process::Command;

/// `elmx` with `args`, its problems on a line each.
fn elmx(args: &[&str]) -> (String, String, i32) {
    match args {
        [command @ ("check" | "build" | "run"), rest @ ..] => {
            elmx_as_is(&[&[*command, "--message-format", "short"], rest].concat())
        }
        _ => elmx_as_is(args),
    }
}

fn elmx_as_is(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(args)
        .env("ELM_HOME", elm_home())
        // A trace exported in the caller's shell would change stderr.
        .env_remove("ELMX_TIMINGS")
        .output()
        .expect("running elmx");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

/// The modules of Elm's default imports (`Elm/Compiler/Imports.hs`).
const CORE_MODULES: [&str; 11] = [
    "Basics",
    "Debug",
    "List",
    "Maybe",
    "Result",
    "String",
    "Char",
    "Tuple",
    "Platform",
    "Platform.Cmd",
    "Platform.Sub",
];

/// A scratch `ELM_HOME` whose packages hold a stand-in elm/core 1.0.5: one module per default
/// import, so `dump types` resolves them without the real package installed. Built once:
/// the tests run on parallel threads.
fn elm_home() -> &'static str {
    static HOME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HOME.get_or_init(build_elm_home)
}

fn build_elm_home() -> String {
    let home = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("elm-home");
    let packages = home.join("0.19.1/packages");
    stub_package(&packages, "elm/core", "1.0.5", &CORE_MODULES, "");
    // Every application lists elm/json too.
    let core = "\"elm/core\": \"1.0.0 <= v < 2.0.0\"";
    stub_package(&packages, "elm/json", "1.1.3", &["Json.Decode", "Json.Encode"], core);
    home.to_string_lossy().into_owned()
}

/// A package whose modules each define one value.
fn stub_package(
    packages: &std::path::Path,
    name: &str,
    version: &str,
    modules: &[&str],
    deps: &str,
) {
    let dir = packages.join(name).join(version);
    let exposed: Vec<String> = modules.iter().map(|m| format!("\"{m}\"")).collect();
    let json = format!(
        "{{\"type\": \"package\", \"name\": \"{name}\", \"summary\": \"\", \"license\": \"BSD-3-Clause\", \"version\": \"{version}\", \"exposed-modules\": [{}], \"elm-version\": \"0.19.0 <= v < 0.20.0\", \"dependencies\": {{{deps}}}, \"test-dependencies\": {{}}}}",
        exposed.join(", ")
    );
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("elm.json"), json).unwrap();
    for m in modules {
        let path = dir.join("src").join(format!("{}.elm", m.replace('.', "/")));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("module {m} exposing (..)\n{}\n\nstub =\n    0\n", stub_decls(m)),
        )
        .unwrap();
    }
}

/// What a stand-in elm/core module declares so that the default imports resolve: the types
/// and the operator they expose.
fn stub_decls(module: &str) -> &'static str {
    match module {
        "Basics" => "\n\ntype Int\n    = Int\n\n\ntype Float\n    = Float\n",
        "List" => "\n\ninfix right 5 (::) = cons\n\n\ncons a b =\n    b\n",
        "Maybe" => "\n\ntype Maybe a\n    = Just a\n    | Nothing\n",
        "Result" => "\n\ntype Result e a\n    = Ok a\n    | Err e\n",
        "String" => "\n\ntype String\n    = String\n",
        "Char" => "\n\ntype Char\n    = Char\n",
        "Platform" => "\n\ntype Program flags model msg\n    = Program\n",
        "Platform.Cmd" => "\n\ntype Cmd msg\n    = Cmd\n",
        "Platform.Sub" => "\n\ntype Sub msg\n    = Sub\n",
        _ => "",
    }
}

fn write(name: &str, text: &str) -> String {
    let p = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&p, text).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn dump_types_of_the_literals_fixture() {
    let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/literals/src/Main.elm");
    let (out, _, code) = elmx(&["dump", "types", f]);
    assert_eq!(code, 0);
    assert_eq!(out, "x : number\nf : a -> a\n");
}

#[test]
fn x_equals_one_dumps_as_number() {
    let f = write("x1.elm", "x = 1\n");
    assert_eq!(elmx(&["dump", "types", &f]).0, "x : number\n");
    assert_eq!(
        elmx(&["dump", "types", &f, "--json"]).0,
        "[{\"name\":\"x\",\"type\":\"number\"}]\n"
    );
    assert_eq!(elmx(&["dump", "types", "--json", &f]).0, elmx(&["dump", "types", &f, "--json"]).0);
}

#[test]
fn dump_types_of_every_expression() {
    // Outer first; the end is exclusive (Elm's regions); variables named per line.
    let f = write("exprs.elm", "f y =\n    [ y, y ]\n");
    let (out, err, code) = elmx(&["dump", "types", "--expressions", &f]);
    assert_eq!((out.as_str(), code), ("2:5-2:13 List a\n2:7-2:8 a\n2:10-2:11 a\n", 0), "{err}");
    assert_eq!(
        elmx(&["dump", "types", &f, "--json", "--expressions"]).0,
        "[{\"start\":{\"line\":2,\"col\":5},\"end\":{\"line\":2,\"col\":13},\"type\":\"List a\"},\
         {\"start\":{\"line\":2,\"col\":7},\"end\":{\"line\":2,\"col\":8},\"type\":\"a\"},\
         {\"start\":{\"line\":2,\"col\":10},\"end\":{\"line\":2,\"col\":11},\"type\":\"a\"}]\n"
    );
    // Only `dump types` takes it.
    assert_eq!(elmx(&["dump", "cst", "--expressions", &f]).2, 2);
}

#[test]
fn dump_tokens_and_cst_of_a_small_file() {
    let f = write("small.elm", "x = 1\n");
    let tokens = "LowerName      0..1 \"x\"\nWhitespace     1..2 \" \"\nEquals         2..3 \"=\"\nWhitespace     3..4 \" \"\nInt            4..5 \"1\"\nNewline        5..6 \"\\n\"\n";
    assert_eq!(elmx(&["dump", "tokens", &f]).0, tokens);
    // Nodes own their leading trivia: the literal starts after the token `=` (index 2).
    let cst = "File 0..6\n  ValueDecl 0..5\n    ELiteral 3..5\n  Eof 5..6\n";
    assert_eq!(elmx(&["dump", "cst", &f]).0, cst);
}

#[test]
fn help_documents_every_dump_format() {
    let (out, _, code) = elmx(&["--help"]);
    assert_eq!(code, 0);
    for needle in [
        "dump tokens",
        "dump cst",
        "dump types",
        "--expressions",
        "first_token",
        "\"name\"",
        "elmx check",
        "EXIT CODES",
    ] {
        assert!(out.contains(needle), "--help lacks {needle:?}");
    }
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(elmx(&["dump"]).2, 2);
    assert_eq!(elmx(&["dump", "types", "--json"]).2, 2);
    assert_eq!(elmx(&["dump", "types", "a.elm", "b.elm"]).2, 2);
    assert_eq!(elmx(&["check", "/nonexistent/dir"]).2, 2);
}

#[test]
fn dump_usage_errors_say_what_was_wrong() {
    // regress: M4-ACC-R4 (a bad flag printed only the usage text)
    for (args, reason) in [
        (&["dump", "types", "a.elm", "--bogus"][..], "dump types: unknown option \"--bogus\""),
        (&["dump", "cst", "--json", "a.elm", "--json"], "dump cst: --json given twice"),
        (
            &["dump", "tokens", "a.elm", "--expressions"],
            "dump tokens: unknown option \"--expressions\"",
        ),
        (&["dump", "types", "a.elm", "b.elm"], "dump types: one file only (also got \"b.elm\")"),
        (&["dump", "types", "--json"], "dump types: which file?"),
    ] {
        let (_, stderr, code) = elmx(args);
        assert_eq!(code, 2, "{args:?}");
        assert!(stderr.starts_with(reason), "{args:?}: {stderr}");
    }
}

#[test]
fn check_names_the_file_of_each_diagnostic() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/header-only");
    let (stdout, stderr, code) = elmx(&["check", dir]);
    assert_eq!((stdout.as_str(), code), ("Main: rejected (syntax)\n", 1));
    let file = std::path::Path::new(dir).join("src/Main.elm").display().to_string();
    assert!(stderr.starts_with(&format!("{file}:5:1: error [syntax 1001]")), "{stderr}");
}

/// Every node kind but `InfixDecl` (kernel packages only; `cst_shapes` covers it), by name.
const KINDS: &[&str] = &[
    "File",
    "ModuleHeader",
    "ModuleName",
    "EffectManager",
    "ManagerField",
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
    "PortDecl",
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
    "EGlsl",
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
    // An effect header outside the kernel still parses (the rule is a diagnostic); the GLSL
    // block, the `Error` (a stray `)`) and the `Missing` (no body) are errors, as intended.
    let everything = "effect module Main where { command = C } exposing (..)\n\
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
        port p : Int -> Cmd msg\n\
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
        s =\n\
        \x20   [glsl| |]\n\
        \n\
        \n\
        e = )\n\
        \n\
        \n\
        m =\n";
    let f = write("every-kind.elm", everything);
    let (out, err, code) = elmx(&["dump", "cst", &f]);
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
    let json = r#"{"type": "application", "source-directories": ["src"], "elm-version": "0.19.1",
        "dependencies": {"direct": {"elm/core": "1.0.5", "elm/json": "1.1.3"}, "indirect": {}},
        "test-dependencies": {"direct": {}, "indirect": {}}}"#;
    std::fs::write(dir.join("elm.json"), json).unwrap();
    let main = "module Main exposing (..)\n\nimport Missing\nimport Json.Decode\n\n\nx =\n    1\n";
    std::fs::write(dir.join("src/Main.elm"), main).unwrap();
    dir.to_string_lossy().into_owned()
}

#[test]
fn check_defaults_to_main() {
    // An error only the `main` checks find: rejected by default, accepted through Patterns.
    let dir = app_dir("main-default-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
        "module Main exposing (..)\n\n\nmain =\n    ()\n",
    )
    .unwrap();
    let (out, err, code) = elmx(&["check", &dir]);
    assert_eq!((out.as_str(), code), ("Main: rejected (main)\n", 1), "{err}");
    assert!(err.contains("[main 6001]"), "{err}");
    assert_eq!(elmx(&["check", &dir, "--through", "patterns"]).0, "Main: ok\n");
    assert!(elmx(&["--help"]).0.contains("or main (the default"));
}

#[test]
fn a_mismatch_names_the_types_that_differ() {
    // regress: M5-CP6-R1-B1: the message was built after unification had linked the two
    // sides, so a pair of private structures printed one merged type twice.
    let dir = app_dir("mismatch-message-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
        "module Main exposing (..)\n\n\na : List Int -> Int\na _ =\n    0\n\n\nb =\n    a [ \"s\" ]\n\n\nk : List Int\nk =\n    []\n\n\nappend : List x -> List x -> List x\nappend p _ =\n    p\n\n\nj =\n    append k [ \"x\" ]\n\n\nc : List String\nc =\n    [ 1.5 ]\n",
    )
    .unwrap();
    let (_, err, code) = elmx(&["check", &dir]);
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

#[test]
fn check_through_a_phase() {
    // regress: 6988ec8
    let dir = app_dir("through-app");
    // The default is `main`; the missing import is an Imports error there, and through Names.
    let (out, err, code) = elmx(&["check", &dir]);
    assert_eq!((out.as_str(), code), ("Main: rejected (imports)\n", 1), "{err}");
    assert!(err.contains("[imports 2001]"), "{err}");
    assert_eq!(elmx(&["check", &dir, "--through", "types"]).0, out);
    assert_eq!(elmx(&["check", &dir, "--through", "names"]).0, out);
    // Through Syntax, imports decide nothing.
    let (out, err, code) = elmx(&["check", &dir, "--through", "syntax"]);
    assert_eq!((out.as_str(), err.as_str(), code), ("Main: ok\n", "", 0));
    // An unknown phase is a usage error.
    let (_, err, code) = elmx(&["check", &dir, "--through", "typos"]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown phase") && err.contains("the phases are syntax,"), "{err}");
    assert_eq!(elmx(&["check", &dir, "--through"]).2, 2);
}

#[test]
fn check_reports_every_error_of_a_file_with_a_syntax_error() {
    // S3 (plan M5). A syntax error, a type error and an unknown name, each in its own item:
    // all three are reported, and the syntax error still decides the verdict.
    let dir = app_dir("s3-app");
    let main = "module Main exposing (..)\n\n\na =\n    1 +\n\n\nb : ()\nb =\n    \"s\"\n\n\nc =\n    undefinedName\n";
    std::fs::write(std::path::Path::new(&dir).join("src/Main.elm"), main).unwrap();
    let (out, err, code) = elmx(&["check", &dir]);
    assert_eq!((out.as_str(), code), ("Main: rejected (syntax)\n", 1), "{err}");
    let kinds: Vec<&str> = err.lines().map(|l| l.split(": ").nth(1).unwrap_or_default()).collect();
    assert_eq!(kinds, ["error [syntax 1001]", "error [types 4001]", "error [names 3001]"], "{err}");
}

#[test]
fn check_lists_a_rejected_dependency() {
    // A home whose elm/json imports a module nobody has: Elm would never have built it, so
    // elmx reports it as a dependency failure.
    let home = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bad-elm-home");
    let packages = home.join("0.19.1/packages");
    stub_package(&packages, "elm/core", "1.0.5", &CORE_MODULES, "");
    let core = "\"elm/core\": \"1.0.0 <= v < 2.0.0\"";
    stub_package(&packages, "elm/json", "1.1.3", &["Json.Broken", "Json.Encode"], core);
    std::fs::write(
        packages.join("elm/json/1.1.3/src/Json/Broken.elm"),
        "module Json.Broken exposing (..)\n\nimport Nowhere\n\n\nstub =\n    0\n",
    )
    .unwrap();
    let dir = app_dir("dependency-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
        "module Main exposing (..)\n\nimport Json.Broken\n\n\nx =\n    1\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(["check", "--message-format=short", &dir])
        .env("ELM_HOME", &home)
        .output()
        .unwrap();
    let (stdout, stderr) =
        (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        stdout, "Main: blocked\ndependency elm/json Json.Broken: rejected (imports)\n",
        "{stderr}"
    );
    // The blocked module says why, at its import of the failed one.
    let main = std::path::Path::new(&dir).join("src/Main.elm");
    let note = format!(
        "{}:3:8: note [imports 2006]: `Json.Broken` has problems, so this module is not checked\n",
        main.display()
    );
    assert!(stderr.contains(&note), "{stderr}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn check_notes_an_import_cycle_and_what_it_blocks() {
    let dir = app_dir("cycle-app");
    let src = std::path::Path::new(&dir).join("src");
    for (name, import) in [("Main", "A"), ("A", "B"), ("B", "A")] {
        let text = format!("module {name} exposing (..)\n\nimport {import}\n\n\nx =\n    1\n");
        std::fs::write(src.join(format!("{name}.elm")), text).unwrap();
    }
    let (out, err, code) = elmx(&["check", &dir]);
    assert_eq!(
        (out.as_str(), code),
        ("A: import cycle\nB: import cycle\nMain: blocked\n", 1),
        "{err}"
    );
    let cycle =
        |next| format!("this import is part of an import cycle of 2 modules, through `{next}`");
    let path = |m: &str| src.join(format!("{m}.elm")).display().to_string();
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
fn elmx_has_its_own_json_whatever_the_project_depends_on() {
    // `elm init` makes every project depend on elm/json, whose modules need JavaScript.
    let home = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("json-elm-home");
    let packages = home.join("0.19.1/packages");
    stub_package(&packages, "elm/core", "1.0.5", &CORE_MODULES, "");
    let core = "\"elm/core\": \"1.0.0 <= v < 2.0.0\"";
    stub_package(&packages, "elm/json", "1.1.3", &["Json.Decode", "Json.Encode"], core);
    let dir = app_dir("own-json-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
        "module Main exposing (..)\n\nimport Json.Decode\n\n\nx =\n    Json.Decode.decodeString Json.Decode.int \"1\"\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(["check", "--message-format=short", &dir])
        .env("ELM_HOME", &home)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "Main: ok\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_problem_is_shown_with_its_source_and_a_way_out() {
    let f = write(
        "Slip.elm",
        "module Slip exposing (main)\n\n\nmain =\n    greet { name = \"Ann\" }\n\n\ngreet user =\n    \"Hé \" ++ user.nme\n",
    );
    let (out, err, code) = elmx_as_is(&["check", &f]);
    let dashes =
        "-".repeat(80_usize.saturating_sub("-- TYPE MISMATCH  :5:11".len() + f.len()).max(2));
    let want = format!(
        "-- TYPE MISMATCH {dashes} {f}:5:11\n\nThe argument of `greet` has the wrong type:\n\n\
         5|     greet {{ name = \"Ann\" }}\n             ^^^^^^^^^^^^^^^^\n\nIt is:\n\n    {{ name : String }}\n\n\
         But `greet` needs:\n\n    {{ a | nme : String }}\n\n\
         Hint: the field `nme` is missing. Is `name` a slip for it?\n\n1 error in 1 module.\n"
    );
    assert_eq!((out.as_str(), err.as_str(), code), ("", want.as_str(), 1));

    let (out, err, code) = elmx_as_is(&["check", "--message-format=json", &f]);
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
            "Unknown.elm",
            &format!("module Unknown exposing (main)\n\n\nmain =\n    {wrong}\n"),
        );
        let mut command = Command::new(env!("CARGO_BIN_EXE_elmx"));
        // elmx's own core library.
        let out = command.args(["check", &f]).output().expect("running elmx");
        let err = String::from_utf8_lossy(&out.stderr).replace('\n', " ");
        assert!(err.contains("Did you mean ") && err.contains(right), "{wrong}: {err}");
    }
}

#[test]
fn check_finds_the_project_around_it() {
    let store = concat!(env!("CARGO_MANIFEST_DIR"), "/../../programs/links/src/Store.elm");
    let (out, err, code) = elmx_as_is(&["check", store]);
    assert_eq!((out.as_str(), err.as_str(), code), ("No errors in 4 modules.\n", "", 0));
}

#[test]
fn the_links_service_is_right() {
    let links = concat!(env!("CARGO_MANIFEST_DIR"), "/../../programs/links");
    let (out, err, code) = elmx(&["check", links]);
    assert_eq!(
        (out.as_str(), err.as_str(), code),
        ("Main: ok\nMainTest: ok\nStore: ok\nToken: ok\n", "", 0)
    );
}

#[test]
fn check_hides_a_dependency_only_a_broken_module_reaches() {
    // As above, but `Main` has a syntax error: Elm never reads elm/json, so elmx (which reads
    // it to check `Main`'s other declarations) does not list it.
    let home = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bad-elm-home-2");
    let packages = home.join("0.19.1/packages");
    stub_package(&packages, "elm/core", "1.0.5", &CORE_MODULES, "");
    let core = "\"elm/core\": \"1.0.0 <= v < 2.0.0\"";
    stub_package(&packages, "elm/json", "1.1.3", &["Json.Broken", "Json.Encode"], core);
    std::fs::write(
        packages.join("elm/json/1.1.3/src/Json/Broken.elm"),
        "module Json.Broken exposing (..)\n\nimport Nowhere\n\n\nstub =\n    0\n",
    )
    .unwrap();
    let dir = app_dir("hidden-dependency-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
        "module Main exposing (..)\n\nimport Json.Broken\n\n\nx =\n    1 +\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(["check", "--message-format=short", &dir])
        .env("ELM_HOME", &home)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(stdout, "Main: rejected (syntax)\n", "{stderr}");
    assert!(!stderr.contains("Json.Broken"), "{stderr}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn check_explains_a_module_a_dependency_shadows() {
    // regress: ce73ad6
    // Elm never reads `src/Json/Decode.elm` here (a dependency exposes `Json.Decode`): `elm make
    // src/Main.elm` and `elm make src/Json/Decode.elm` both succeed (checked with elm 0.19.1),
    // so the project is fine. (A local `List.elm` would make Main's default `import List`
    // ambiguous, as in Elm.)
    let _ = std::fs::remove_dir_all(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shadowed-app"),
    );
    let dir = app_dir("shadowed-app");
    let src = std::path::Path::new(&dir).join("src");
    std::fs::write(src.join("Main.elm"), "module Main exposing (..)\n\n\nx =\n    1\n").unwrap();
    std::fs::create_dir_all(src.join("Json")).unwrap();
    std::fs::write(
        src.join("Json/Decode.elm"),
        "module Json.Decode exposing (y)\n\n\ny =\n    nope\n",
    )
    .unwrap();
    let (out, err, code) = elmx(&["check", &dir]);
    assert_eq!(
        out, "Json.Decode: not compiled (elm/core exposes a module of this name)\nMain: ok\n",
        "{err}"
    );
    assert_eq!((err.as_str(), code), ("", 0));
}

#[test]
fn check_takes_its_option_on_either_side_and_says_what_is_wrong() {
    let dir = app_dir("args-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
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
        assert_eq!(elmx(&args).0, "Main: ok\n", "{args:?}");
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
        (vec!["dump", "ast", "x.elm"], "dump: expected tokens, cst or types"),
    ] {
        let (_, err, code) = elmx(&args);
        assert!(code == 2 && err.contains(says), "{args:?}: {err}");
    }
}

#[test]
fn version_names_the_build() {
    let (out, _, code) = elmx(&["--version"]);
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    assert_eq!((out, code), (format!("elmx {} ({build})\n", env!("CARGO_PKG_VERSION")), 0));
}

#[test]
fn every_thread_count_prints_the_same_bytes() {
    // I8 at the CLI (plan M6): the output is identical at every thread count, stdout and
    // stderr. Several modules, errors in two of them.
    let dir = app_dir("jobs-app");
    let src = std::path::Path::new(&dir).join("src");
    std::fs::write(
        src.join("Main.elm"),
        "module Main exposing (..)\n\nimport A\nimport B\nimport C\n\n\nmain_ =\n    A.a + B.b + C.c\n",
    )
    .unwrap();
    std::fs::write(src.join("A.elm"), "module A exposing (a)\n\n\na =\n    1\n").unwrap();
    std::fs::write(src.join("B.elm"), "module B exposing (b)\n\n\nb =\n    \"x\" + 1\n").unwrap();
    std::fs::write(src.join("C.elm"), "module C exposing (c)\n\nimport A\n\n\nc =\n    A.nope\n")
        .unwrap();
    let default = elmx(&["check", &dir]);
    assert_eq!(default.2, 1, "{default:?}");
    for jobs in ["1", "2", "4"] {
        assert_eq!(elmx(&["check", &dir, "--jobs", jobs]), default, "--jobs {jobs}");
    }
    for _ in 0..4 {
        assert_eq!(elmx(&["check", &dir]), default, "a repeated run");
    }
}

#[test]
fn timings_name_every_phase_in_order() {
    let dir = app_dir("timings-app");
    std::fs::write(
        std::path::Path::new(&dir).join("src/Main.elm"),
        "module Main exposing (..)\n\n\nx =\n    1\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_elmx"))
        .args(["check", "--message-format=short", &dir])
        .env("ELM_HOME", elm_home())
        .env("ELMX_TIMINGS", "1")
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
    let (_, quiet, _) = elmx(&["check", &dir]);
    assert!(!quiet.contains("timing "), "{quiet}");
}

#[test]
fn a_reader_that_goes_away_ends_output_not_the_exit_code() {
    // regress: M6-ACC-F1 (`elmx check DIR | head -1` panicked on the broken pipe, exit 101)
    let dir = app_dir("pipe-app");
    let src = std::path::Path::new(&dir).join("src");
    std::fs::write(
        src.join("Main.elm"),
        "module Main exposing (..)\n\nimport Bad\n\n\nx =\n    1\n",
    )
    .unwrap();
    std::fs::write(src.join("Bad.elm"), "module Bad exposing (y)\n\n\ny =\n    \"s\" + 1\n")
        .unwrap();
    for stream in ["stdout", "stderr"] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_elmx"));
        cmd.args(["check", "--message-format=short", &dir])
            .env("ELM_HOME", elm_home())
            .env_remove("ELMX_TIMINGS");
        if stream == "stdout" {
            cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        } else {
            cmd.stderr(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
        }
        let mut child = cmd.spawn().unwrap();
        // Close the reading end before elmx writes: every write meets a broken pipe.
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
        Command::new(env!("CARGO_BIN_EXE_elmx")).arg("--version").stdout(full).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("writing to stdout failed"), "{out:?}");
}
