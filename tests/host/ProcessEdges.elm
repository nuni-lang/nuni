module Main exposing (main)

import Bytes
import Console
import Process
import Sink
import Stream
import Task exposing (Task)


show : String -> Task String a -> Task String ()
show name task =
    Task.attempt task |> Task.andThen (\result -> Console.print (name ++ " " ++ Debug.toString result))


main : Task String ()
main =
    let
        run =
            Process.start "/bin/sh" [ "-c", "sleep 0.03; exit 5" ] Process.errorToString

        quiet =
            Stream.every 10000 |> Stream.map (\_ -> Bytes.empty)

        feed source child =
            Stream.into (Sink.mapError Stream.errorToString child.stdin) source
    in
    Task.sequence
        [ show "shared writes"
            (Process.start "wc" [ "-c" ] Process.errorToString
                (\child ->
                    Sink.open (Sink.mapError Stream.errorToString child.stdin)
                        (\input -> Task.concurrent (List.repeat 2 (Sink.write (Bytes.fromString (String.repeat 300000 "x")) input)))
                        |> Task.andThen (\_ -> Stream.collect child.stdout |> Task.mapError Stream.errorToString)
                        |> Task.map Bytes.toStringLossy
                )
            )
        , show "wait twice" (run (\child -> Task.concurrent [ Process.wait child, Process.wait child ]))
        , show "quiet input" (quiet |> Process.pipe "/bin/sh" [ "-c", "printf done" ] Process.errorToString |> Stream.collect |> Task.map Bytes.toStringLossy |> Task.timeout 300)
        , show "failed input" (Process.start "cat" [] Process.errorToString (\child -> Task.attempt (feed (Stream.fromTask (Task.fail "bad")) child) |> Task.andThen (\_ -> Task.timeout 200 (Process.wait child))))
        , show "cancelled input" (Process.start "cat" [] Process.errorToString (\child -> Task.timeout 20 (feed quiet child) |> Task.andThen (\_ -> Task.timeout 200 (Process.wait child))))
        ]
        |> Task.map (\_ -> ())
