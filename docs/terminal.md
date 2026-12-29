# Terminals

Built on 2026-12-29 as the package `nuni/terminal`, in a repository of its own, after two reviews by Codex. What it needs of the library is in `Console`.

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
type Text                                              -- Eq, Append; one line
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

type Error = NoTerminal | Busy | Cancelled | NoChoices | Failed String
errorToString : Error -> String

ask : String -> Task Error String
confirm : String -> Task Error Bool
choose : String -> (a -> String) -> List a -> Task Error a
chooseMany : String -> (a -> String) -> List a -> Task Error (List a)
```

## What the library gets for it

What needs C is in nuni itself, so `Console` gets this:

```nuni
type Error = NoTerminal | Busy | Failed String
errorToString : Error -> String

withKeys : (Error -> x) -> (Stream x Bytes -> Task x a) -> Task x a      -- each key at once, and not shown
withStatusLine : ((String -> Task x ()) -> Task x a) -> Task x a         -- a line below all that is printed
errorSize : () -> Maybe { columns : Int, rows : Int }                    -- as size, of standard error
```

### Keys

- They are bytes as the terminal sends them, Enter as `\r`, in pieces of any size: one key may come in two, and two in one. The package makes keys of them, as that needs a memory and, for Escape alone, a decision about time.
- They are read from the terminal itself (`/dev/tty`) and not from standard input, so that `ls | program` can ask which one.
- Without a terminal, or in the background of a shell, it is `NoTerminal` before the function is called. A second reader is `Busy`, also while `Console.readSecret` waits, and does not wait, as it would
  wait for itself if one is inside the other. `readSecret` has no way to say so: while others read keys it is `Nothing` at once. If the terminal goes away meanwhile, the stream fails: ended silently, a program that also waits for a clock would go on without keys.
- The stream works only inside of the function. Later it fails.
- The terminal is as it was after success, failure, cancelling, Ctrl-C, `Process.exit` and a crash, before the message of the crash is written. With SIGKILL nothing can be done. Ctrl-Z gives it back
  before the program stops, and takes it again when that goes on.
- Ctrl-C and Ctrl-Z do what they always do. Having them as keys would be another function.

### The status line

- What is printed or logged meanwhile, by any part of the program, comes above it: the line is taken away, the text is written, and the line is there again. So this is in the library, as
  `Log` and `Console.print` know nothing of the package. It counts for standard output only if that is a terminal.
- After a text without an end of line, as from `Console.write`, it comes back once that line has ended.
- If there is one already, the second one shows nothing and its task runs as usual. The same without a terminal.
- While keys are read it is away, and it comes back after that.
- It is never more than one line: the terminal is told not to go on in the next one, so it cuts what is too long. What is given after the end is ignored.
- Of what a terminal obeys only colors and the like get through; line ends and all else become `?`.

## How the package behaves

- `ask` takes an empty line. `confirm` is `False` for Enter alone. Escape is `Cancelled`.
- `choose` of an empty list is `NoChoices` at once, `chooseMany` of one is `[]` at once. `chooseMany` gives them in the order of the list, and may give none.
- Equal labels are no problem, as it counts by place. If nothing fits what is typed, Enter does nothing.
- Questions need standard error to be a terminal too, as that is where they are seen. Else they are `NoTerminal`.
- Two `Text` are equal if they look the same, however they were put together: `text "ab" == text "a" ++ text "b"`. The innermost color counts.
- `width` is an estimate that knows of wide characters, accents that stand on others, and emoji of several parts. No two terminals agree in all of them.
- `NO_COLOR` with any text turns colors off, but not `bold` and the status. `TERM=dumb` turns all off.

## Why so

- **`text` shows what a terminal would obey**, as `\n` or `\u001b`. The name of a file or an answer from a server can hold such characters. They cannot clear the screen, and one sees that
  they are there. So a `Text` is always one line.
- **`Color` hides what it is**, so that others, as `rgb`, can be added without breaking a program.
- **Only the seven colors that every terminal has.** The user has chosen how these look. Any other color cannot know whether it is on light or on dark.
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
| The screen came back after the end and after Ctrl-C, but **not after a crash** in `update` | `withKeys` gives back its part. The second screen and the cursor get a function of their own in `Console` that the runtime ends in the same way |
| Two keys at once, or one in two pieces, were not understood | The package reads keys properly (`Terminal.Key`), as `choose` needs that too |
| A new size was seen only at the next event | `Console.sizes`, a stream, is added with `Terminal.App`; it changes nothing that is there |
| Not tried: Ctrl-C as a key, as an editor may want it; the mouse; pasted text | Also added then, beside `withKeys` as it is |

The trial was made before `withKeys` was there, so it read standard input and had the terminal prepared from outside.

## Known limits

- After Ctrl-Z and `fg` a question is drawn again at the next key, and not at once.
- What is typed ahead for a second question is lost if it came together with the Enter of the first one.
- If the window becomes narrower than a line that is shown, the terminal may leave a part of the old one.
