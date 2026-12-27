# nuni/cli

Reads the arguments of a [nuni](https://github.com/nuni-lang/nuni) program into types, and writes its `--help` from the same description.

```sh
nuni add github.com/nuni-lang/cli
```

```nuni
module Main exposing (main)

import Cli
import Console
import Task exposing (Task)


main : Task String ()
main =
    Cli.command "greet" "Greets somebody." greet
        |> Cli.with (Cli.option "times" Cli.int |> Cli.short 't' |> Cli.default 1 |> Cli.help "How often")
        |> Cli.with (Cli.argument "name" Cli.string |> Cli.help "Whom to greet")
        |> Cli.run


greet : Int -> String -> Task String ()
greet times name =
    Console.print (String.join "\n" (List.repeat times ("Hello " ++ name)))
```

```
$ greet --times x
greet: --times cannot be "x": expected a whole number
greet: <name> is missing
Usage: greet [OPTIONS] <name>
```

There are flags, options that may be missing or come from an environment variable, programs with several commands as `git` has, and values
such as paths, addresses, durations and types of your own.

All of it: `nuni doc Cli`.

## Where it is made

This repository is written from [`packages/cli`](https://github.com/nuni-lang/nuni/tree/master/packages/cli) of nuni, where its issues and
changes belong. nuni is an alpha version, so both may change.

It is under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you like.
