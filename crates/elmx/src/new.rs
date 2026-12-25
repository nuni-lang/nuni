//! `elmx new`: a project to begin with, with a program, its test and nothing else.

use std::path::Path;
use std::process::ExitCode;

use super::{Output, USAGE};

const FILES: [(&str, &str); 5] = [
    (
        "elm.json",
        r#"{
    "type": "application",
    "source-directories": [
        "src"
    ],
    "elm-version": "0.19.1",
    "dependencies": {
        "direct": {
            "elm/core": "1.0.5"
        },
        "indirect": {}
    },
    "test-dependencies": {
        "direct": {},
        "indirect": {}
    }
}
"#,
    ),
    (
        "src/Main.elm",
        r#"module Main exposing (greeting, main)

import Console
import Env
import Task exposing (Task)


main : Task String ()
main =
    Console.print (greeting Env.arguments)


greeting : List String -> String
greeting names =
    case names of
        [] ->
            "Hello!"

        _ ->
            "Hello, " ++ String.join " and " names ++ "!"
"#,
    ),
    (
        "tests/MainTest.elm",
        r#"module MainTest exposing (greeting)

import Expect
import Main
import Test exposing (Test, describe, test)


greeting : Test
greeting =
    describe "greeting"
        [ test "greets nobody in particular"
            (\_ -> Main.greeting [] |> Expect.equal "Hello!")
        , test "greets everybody"
            (\_ -> Main.greeting [ "Ada", "Grace" ] |> Expect.equal "Hello, Ada and Grace!")
        ]
"#,
    ),
    (".gitignore", ".elmx/\n"),
    (
        "README.md",
        "```sh\nelmx run -- Ada    # builds and runs src/Main.elm\nelmx test          # runs tests/\n\
         elmx check         # finds errors and builds nothing\nelmx format\n\
         elmx build --release -o program\n```\n",
    ),
];

pub(super) fn command(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let [place] = args else {
        return Err(format!("new: which directory? (`.` for this one)\n{USAGE}"));
    };
    if place.starts_with('-') {
        return Err(format!("new: unknown option {place:?}\n{USAGE}"));
    }
    let dir = Path::new(place);
    if let Some((name, _)) = FILES[..3].iter().find(|(name, _)| dir.join(name).exists()) {
        return Err(format!("new: {} is there already", dir.join(name).display()));
    }
    for (name, text) in FILES {
        let path = dir.join(name);
        let error = |e: std::io::Error| format!("new: {}: {e}", path.display());
        std::fs::create_dir_all(path.parent().expect("in the project")).map_err(error)?;
        // A repository may have these.
        if !path.exists() {
            std::fs::write(&path, text).map_err(error)?;
        }
    }
    let first = if *place == "." { String::new() } else { format!("cd {place} && ") };
    outln!(o, "A new project is in {place}. To run it: {first}elmx run");
    Ok(ExitCode::SUCCESS)
}
