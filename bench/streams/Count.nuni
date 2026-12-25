module Main exposing (main)

import Console
import Stream
import Task exposing (Task)


main : Task String ()
main =
    Console.stdin
        |> Stream.lines
        |> Stream.fold (\line n -> n + String.length line) 0
        |> Task.andThen (\n -> Console.print (String.fromInt n))
