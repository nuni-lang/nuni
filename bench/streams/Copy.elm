module Main exposing (main)

import Console
import Stream
import Task exposing (Task)


main : Task String ()
main =
    Console.stdin |> Stream.into Console.stdout
