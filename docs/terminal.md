# Terminals

Proposed on 2026-12-29, as the package `nuni/terminal`. Not built. The examples were compiled with a prototype. Colors and the status line were run too; the questions only give
`NoTerminal` in it, as they need something of the library that is not there yet.

For a program that a person uses in a terminal: colors, a line that says how far it is, and questions. No programs that fill the whole screen, see below.

## Colors

```nuni
failed : String -> String -> Text
failed file reason =
    (Terminal.text "error: " |> Terminal.color Red |> Terminal.bold) ++ Terminal.text (file ++ ": " ++ reason)


main : Task String ()
main =
    Terminal.print (failed "deploy.toml" "no such file")
```

A `Text` is a value that knows its colors. Only `print` decides whether they are written: not into a file or another program, and not if the user has set `NO_COLOR`. So nothing that makes a
`Text` has to ask, and a test compares it as any other value.

## How far it is

```nuni
upload : List String -> Task x ()
upload files =
    let
        part n =
            toFloat n / toFloat (List.length files)
    in
    Terminal.withStatus
        (\status ->
            List.indexedMap (\n file -> ( n, file )) files
                |> Task.forEach
                    (\( n, file ) ->
                        do
                            status (Terminal.bar 20 (part n) ++ Terminal.text (" " ++ file))
                            send file
                    )
        )
```

`status` replaces one line: `███████░░░░░░░░░░░░░ b.html`. It is gone when the task ends, also if it fails. Without a terminal nothing is written.

## Questions

```nuni
deploy : List Server -> Task Terminal.Error ()
deploy servers =
    do
        server <- Terminal.choose "Where to?" (\one -> one.name ++ ", " ++ one.region) servers
        sure <- Terminal.confirm ("Replace what runs on " ++ server.name ++ "?")
        if sure then
            Terminal.print (Terminal.text "Done" |> Terminal.color Green)

        else
            Task.succeed ()
```

`choose` shows the list; arrows move, letters narrow it, Enter takes one. It gives the thing itself and not its number.

## All of it

```nuni
type Text                                              -- Eq, Append
type Color = Red | Green | Yellow | Blue | Magenta | Cyan | Gray

text : String -> Text
color : Color -> Text -> Text
bold, dim, italic, underline : Text -> Text
plain : Text -> String                                 -- without its colors
width : Text -> Int                                    -- the columns it takes: 日 takes two

print : Text -> Task x ()
printError : Text -> Task x ()

withStatus : ((Text -> Task x ()) -> Task x a) -> Task x a
bar : Int -> Float -> Text                             -- so many columns, filled from 0 to 1

type Error = NoTerminal | Cancelled
errorToString : Error -> String

ask : String -> Task Error String
confirm : String -> Task Error Bool
choose : String -> (a -> String) -> List a -> Task Error a
chooseMany : String -> (a -> String) -> List a -> Task Error (List a)
```

## What the library gets for it

What needs C is in nuni itself, so two things are added to `Console`:

```nuni
Console.withKeys : (Stream x Bytes -> Task x a) -> Task x a     -- each key at once, and not shown
Console.errorIsTerminal : () -> Bool                            -- Console.size asks only standard output
```

`withKeys` puts the terminal back as it was however the program ends, but for SIGKILL, as `Console.readSecret` does. Ctrl-C still stops the program.

## Why so

- **`text` leaves out what a terminal would obey.** The name of a file or an answer from a server can hold such characters. They cannot clear the screen or change its colors.
- **Only the seven colors that every terminal has.** The user has chosen how these look, so they can be read on a light and on a dark one. Any other color cannot know that.
- **Questions and the status line go to standard error**, so that `name=$(program)` gets only the answer.
- **A question without a terminal is an error and does not wait.** In a script or in CI the program ends and says why. Such a program should also take the answer as an option.
- **`ask` is there beside `Console.readLine`** as it lets one correct what is typed, and knows whether there is anybody to ask.
- `Console.readSecret` stays where it is, for passwords.

## Left out until a program needs it

- **Programs that fill the screen**, as an editor or `htop`. With `init`, `update` and `view` as in Elm they would suit nuni well, but they are a larger thing of their own: what changed on the
  screen, windows that change their size, the mouse. It would be a module `Terminal.App` on top of this. `withKeys` and `Text` are what it needs, so nothing here is in its way.
- Tables, more colors, links, several status lines at once.
