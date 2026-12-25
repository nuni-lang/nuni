module Main exposing (main)

import Bytes
import Console
import Stream
import Task exposing (Task)


show : String -> Task String a -> Task String ()
show name task =
    Task.attempt task |> Task.andThen (\result -> Console.print (name ++ " " ++ Debug.toString result))


main : Task String ()
main =
    let
        pieces =
            Stream.fromList >> Stream.concatMap (Bytes.fromString >> Task.succeed >> Stream.fromTask)

        quiet =
            Stream.every 10000

        busy =
            Stream.unfold (\i -> Task.succeed (Just ( i, i + 1 ))) 1
    in
    Task.sequence
        [ show "split end" (pieces [ "abc\u{000D}", "\n" ] |> Stream.linesUpTo 3 "long" |> Stream.toList)
        , show "bare CR" (pieces [ "a\u{000D}b\nc\u{000D}" ] |> Stream.lines |> Stream.toList)
        , show "one bad byte" (Stream.fromList [ Bytes.fromList [ 255, 10 ] ] |> Stream.linesUpTo 1 "long" |> Stream.toList)
        , show "invalid prefix"
            (Stream.append (Stream.fromList [ Bytes.fromList [ 226, 97 ] ]) (Stream.map (always Bytes.empty) quiet)
                |> Stream.text
                |> Stream.first
                |> Task.timeout 100
            )
        , show "no room" (Stream.merge [ Stream.fromList [ 1 ] ] |> Stream.buffer 0 |> Stream.toList |> Task.timeout 100)
        , show "merge failure" (Stream.merge [ busy, Stream.fromTask (Task.fail "broken") ] |> Stream.forEach (\_ -> Task.sleep 1) |> Task.timeout 100)
        , show "zip" (Stream.zip quiet (Stream.fromTask (Task.succeed 1) |> Stream.filter (always False)) |> Stream.toList |> Task.timeout 100)
        , show "one task" (Stream.fromList [ 1, 2 ] |> Stream.mapTask 1 (\n -> if n == 1 then Task.succeed n else Debug.todo "second task") |> Stream.first)
        , show "first" (Stream.fromList [ 1, 2 ] |> Stream.concatMap (\n -> if n == 1 then Stream.fromList [ n ] else Debug.todo "pulled twice") |> Stream.first)
        ]
        |> Task.map (\_ -> ())
