//! `nuni new`: a project to begin with, with a program, its test and nothing else.

use std::path::Path;
use std::process::ExitCode;

use nuni_project::manifest;

use super::{Output, USAGE};

const FILES: [(&str, &str); 4] = [
    (
        "src/Main.nuni",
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
        "tests/MainTest.nuni",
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
    (".gitignore", ".nuni/\n.env\n"),
    (
        "README.md",
        "```sh\nnuni run -- Ada    # builds and runs src/Main.nuni\nnuni test          # runs tests/\n\
         nuni check         # finds errors and builds nothing\nnuni format\n\
         nuni build --release -o program\n```\n",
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
    if let Some((name, _)) =
        FILES[..2].iter().chain([&(manifest::FILE, "")]).find(|(name, _)| dir.join(name).exists())
    {
        return Err(format!("new: {} is there already", dir.join(name).display()));
    }
    let manifest =
        format!("[project]\nname = \"{}\"\nnuni = \"{}\"\n", name(dir), manifest::Release::this());
    for (name, text) in [(manifest::FILE, manifest.as_str())].into_iter().chain(FILES) {
        let path = dir.join(name);
        let error = |e: std::io::Error| format!("new: {}: {e}", path.display());
        std::fs::create_dir_all(path.parent().expect("in the project")).map_err(error)?;
        // A repository may have these.
        if !path.exists() {
            std::fs::write(&path, text).map_err(error)?;
        }
    }
    let first = if *place == "." { String::new() } else { format!("cd {place} && ") };
    outln!(o, "A new project is in {place}. To run it: {first}nuni run");
    Ok(ExitCode::SUCCESS)
}

/// A name for the project in `dir`, from the directory's.
fn name(dir: &Path) -> String {
    let full = std::path::absolute(dir).unwrap_or_default();
    let own = full.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let own: String =
        own.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let own = own.trim_matches(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit());
    let own = own.trim_start_matches(|c: char| !c.is_ascii_lowercase());
    if own.is_empty() { "program".to_owned() } else { own.to_owned() }
}
