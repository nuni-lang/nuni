# Logs

Proposed on 2026-12-29, as the package `nuni/log`. Not built. The examples were compiled and run with a prototype.

A server says what happens in it: to a person while it is written, and to a program that searches the lines once it runs. So a line is a message, always the same for the same event, and
fields with what differs.

```nuni
log : Log.Logger
log =
    (if Env.get "LOG" == Just "json" then Log.json else Log.text)
        |> Log.with [ field "service" "shop" ]


pay : Log.Logger -> Order -> Task x ()
pay requestLog order =
    do
        requestLog |> Log.info "order paid" [ field "order" order.id, field "items" order.items ]
        requestLog |> Log.warning "stock is low" [ field "item" "tea", field "left" 2 ]


main : Task String ()
main =
    pay (log |> Log.with [ field "request" "7f3a" ]) { id = 17, items = [ "tea", "cup" ] }
```

As text, and with `LOG=json`:

```
2026-12-29T18:46:38.364309Z info    order paid service="shop" request="7f3a" order=17 items=["tea","cup"]
2026-12-29T18:46:38.364313Z warning stock is low service="shop" request="7f3a" item="tea" left=2
```

```
{"time":"2026-12-29T18:46:38.371922Z","level":"info","message":"order paid","service":"shop","request":"7f3a","order":17,"items":["tea","cup"]}
```

## All of it

```nuni
type Logger
type Level = Debug | Info | Warning | Error
type Field

text : Logger                                  -- lines for people, from Info on
json : Logger                                  -- one JSON object on each line
from : Level -> Logger -> Logger               -- nothing below this level
with : List Field -> Logger -> Logger          -- fields that all of its lines have

field : Encode a => String -> a -> Field       -- anything that can be JSON

debug : String -> List Field -> Logger -> Task x ()
info : String -> List Field -> Logger -> Task x ()
warning : String -> List Field -> Logger -> Task x ()
error : String -> List Field -> Logger -> Task x ()
```

## Why so

- **One `field` for all types**, as `Encode` knows how to write each. No `Log.int` and `Log.string`.
- **A logger is a value.** A program has one at the top level and needs to hand none around. Only what a request adds, such as its number, goes along as an argument, where one can see it.
- **It goes to standard error**, as what a program gives goes to standard output. Files, their rotation and sending them elsewhere are the work of systemd, Docker and the like.
- **It is a `Task`**, as `Console.printError` is: writing can wait.
- **No line can be made up by a visitor.** A message with a line end in it is written as JSON writes it, in both forms. (The prototype does this for fields only.)
- **A package logs nothing by itself.** It gives errors, and the program says what is worth a line.

## Left out until a program needs it

Colors; lines for each request of a server, which would be a function around the handler; other places to write to; leaving out most of many equal lines.

Not known yet: what a line costs. It is to be measured beside Go's `slog` and Rust's `tracing`.
