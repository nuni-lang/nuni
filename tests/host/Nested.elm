module Main exposing (main)

import Cell
import Console
import Task exposing (Task)


pop list =
    case list of
        first :: rest ->
            Just ( rest, first )

        [] ->
            Nothing


main : Task String ()
main =
    Cell.new [ 7 ]
        |> Task.andThen
            (\queue ->
                -- The outer timer is ready behind the inner take, ahead of its join.
                Task.timeout 0 (Task.timeout 10000 (Cell.wait pop queue))
                    |> Task.andThen (\got -> Cell.read queue |> Task.map (Tuple.pair got))
            )
        |> Task.andThen (\result -> Console.print (Debug.toString result))
