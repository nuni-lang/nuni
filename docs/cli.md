# Command lines

Built as proposed on 2026-12-27, as the package [`nuni/cli`](https://github.com/nuni-lang/cli). It reads a program's arguments into types, and writes its `--help` from the
same description. `nuni doc Cli` has all of it; this says why it is so, and what is left.

```nuni
type alias Options =
    { port : Int, host : String, verbose : Bool, directory : Path }


serve : Command Options
serve =
    Cli.command "serve" "Serves the files of a directory over HTTP." Options
        |> Cli.with (Cli.option "port" Cli.int |> Cli.short 'p' |> Cli.default 8080 |> Cli.orEnv "PORT" |> Cli.help "The port to listen on")
        |> Cli.with (Cli.option "host" Cli.string |> Cli.default "127.0.0.1" |> Cli.help "The address to listen on")
        |> Cli.with (Cli.flag "verbose" |> Cli.short 'v' |> Cli.help "Write every request")
        |> Cli.with (Cli.argument "directory" Cli.path |> Cli.help "What to serve")


main : Task String ()
main =
    serve |> Cli.map run |> Cli.run
```

`run : Options -> Task String ()` is the program. `serve --help` writes:

```
Serves the files of a directory over HTTP.

Usage: serve [OPTIONS] <directory>

Arguments:
  <directory>          What to serve

Options:
  -p, --port <int>     The port to listen on [default: 8080, or PORT]
      --host <string>  The address to listen on [default: 127.0.0.1]
  -v, --verbose        Write every request
  -h, --help           Write this
```

and a mistake, on standard error with exit code 2:

```
serve: --port cannot be "abc": expected a whole number
serve: <directory> is missing
Usage: serve [OPTIONS] <directory>
```

All mistakes are told at once, but for an unknown option, which leaves unclear what the words after it are: `there is no option --prot. Did you mean --port?`

## Programs with several commands

Each is a `Command` of its own, and all give the same type, which mostly is the task to run.

```nuni
main =
    Cli.commands "tally" "Counts visits." [ start, addSite ]
        |> Cli.version "0.1.0"
        |> Cli.run


addSite : Command (Task String ())
addSite =
    Cli.command "add-site" "Adds a site." (\name -> Console.print name)
        |> Cli.with (Cli.argument "name" Cli.string)
```

`tally --help` lists the commands, `tally add-site --help` is about the one.

## The module

```nuni
command : String -> String -> a -> Command a                      -- its name, what it does, what to make of its arguments
with : Argument a -> Command (a -> b) -> Command b
map : (a -> b) -> Command a -> Command b
commands : String -> String -> List (Command a) -> Command a
version : String -> Command a -> Command a                        -- adds --version

run : Command (Task String ()) -> Task String ()                  -- reads Env.arguments; writes help and mistakes
parse : Command a -> List String -> Result String a               -- for tests

option : String -> Value a -> Argument a                          -- --port 8080, --port=8080
flag : String -> Argument Bool                                    -- --verbose
argument : String -> Value a -> Argument a                        -- by its place
arguments : String -> Value a -> Argument (List a)                -- all the remaining ones

short : Char -> Argument a -> Argument a                          -- -p 8080, -p8080
help : String -> Argument a -> Argument a
optional : Argument a -> Argument (Maybe a)
default : a -> Argument a -> Argument a
orEnv : String -> Argument a -> Argument a                        -- the environment variable, if it is not in the arguments

string, int, float, path, url, duration                           -- Value String, Value Int, …
choice : Eq a => List ( String, a ) -> Value a                    -- one of these words
value : String -> (String -> Result String a) -> (a -> String) -> Value a
```

## Decisions

- **A pipeline and not `do`.** In a `do`, the second option is known only once the first has a value, so `--help` could not list them. Here all of them are
  known before anything is read. It is also how Elm's JSON pipelines and `elm-cli-options-parser` read.
- **Not derived from the record.** `deriving` could give names and types, but not the help, the short names or the defaults, which are most of it.
- **An option is required** unless it has `optional` or `default`, as types elsewhere say what may be missing.
- **The usual rules**: options and arguments in any order, `-vq` for two flags, `--` ends the options, `-5` is a number where one is expected.
- **The order matters**: `with` fills the function's arguments from first to last, so two of the same type can be exchanged by mistake. A function with
  names, `\port host -> { port, host }`, makes that easier to see.
- **An option twice is a mistake**, and a flag twice is not. The value of an option is the next word, unless that is an option of the same command;
  `--host=--port` says it is meant.
- **`arguments` takes what the others do not need**, so `copy [from]... <to>` works.
- **An empty environment variable is none.** What is wrong in one is told with its name.
- **`with` on `commands`** gives the argument to each of them; it is written after the command's name.
- **Left for later**: completions for shells, options given more than once, colours, questions to the user, and settings that are only read from the
  environment, such as a password.

`grep`, `links`, `site`, `tally` and `watch` use it. `compiler` does not, so that the front end in nuni needs no package.
