# Terminals

Proposed on 2026-12-29, as the package `nuni/terminal`. Not built. The examples were compiled with a prototype. Colors and the status line were run too; the questions only give
`NoTerminal` in it, as they need something of the library that is not there yet.

For a program that a person uses in a terminal: colors, a line that says how far it is, and questions. No programs that fill the whole screen, see below.

## Colors

```nuni
failed : String -> String -> Text
failed file reason =
    (Terminal.text "error: " |> Terminal.color Terminal.red |> Terminal.bold) ++ Terminal.text (file ++ ": " ++ reason)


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
            Terminal.print (Terminal.text "Done" |> Terminal.color Terminal.green)

        else
            Task.succeed ()
```

`choose` shows the list; arrows move, letters narrow it, Enter takes one. It gives the thing itself and not its number.

## All of it

```nuni
type Text                                              -- Eq, Append
type Color                                             -- Eq

text : String -> Text
color : Color -> Text -> Text
red, green, yellow, blue, magenta, cyan, gray : Color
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

- `withKeys` gives what the terminal sends, in pieces of any size: one key may come in two, and two in one. The package makes keys of it.
- It reads from the terminal itself (`/dev/tty`) and not from standard input, so that `ls | program` can ask which one.
- It puts the terminal back as it was however the program ends, but for SIGKILL: also after a crash, and while Ctrl-Z has it stopped. That includes the cursor and the second screen that
  full-screen programs use, as only the runtime is still there after a crash.
- Ctrl-C still stops the program.

## Why so

- **`text` leaves out what a terminal would obey.** The name of a file or an answer from a server can hold such characters. They cannot clear the screen or change its colors.
- **`Color` hides what it is**, so that others, as `rgb`, can be added without breaking a program.
- **Only the seven colors that every terminal has.** The user has chosen how these look, so they can be read on a light and on a dark one. Any other color cannot know that.
- **Questions and the status line go to standard error**, so that `name=$(program)` gets only the answer.
- **A question without a terminal is an error and does not wait.** In a script or in CI the program ends and says why. Such a program should also take the answer as an option.
- **`ask` is there beside `Console.readLine`** as it lets one correct what is typed, and knows whether there is anybody to ask.
- `Console.readSecret` stays where it is, for passwords.

## Left out until a program needs it

- **Programs that fill the screen**, as an editor or `htop`. With `init`, `update` and `view` as in Elm they would suit nuni well, but they are a larger thing of their own: what changed on the
  screen, windows that change their size, the mouse. It would be a module `Terminal.App` on top of this; see below.
- Tables, more colors, links, several status lines at once.

## Is it enough for programs that fill the screen?

Tried on 2026-12-29 with a small one of 50 lines: `init`, `update`, `view` and `events`, which writes only the lines that changed. It ran in a real terminal with keys, a tick each 100 ms and
a window that changed its size. `Stream.merge` puts the events together and `Stream.foldTask` is the loop, so the library has the hard part.

| Seen | What follows |
| --- | --- |
| The screen came back after the end and after Ctrl-C, but **not after a crash** in `update` | The runtime gives it back, in `withKeys`, from the start |
| Two keys at once, or one in two pieces, were not understood | The package reads keys properly, which `choose` needs too |
| A new size was seen only at the next event | `Console.sizes`, a stream, is added with `Terminal.App`; it changes nothing that is there |
| Not tried: Ctrl-C as a key, as an editor may want it; the mouse; pasted text | Also added then, beside `withKeys` as it is |

The trial read standard input and had the terminal prepared from outside, as `withKeys` is not there yet.
