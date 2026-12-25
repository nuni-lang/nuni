module Main exposing (main)

import Console
import Stream
import Task exposing (Task)


amount : String -> Maybe Int
amount line =
    case String.split "," line of
        [ _, name, n, _ ] ->
            if name == "carol" then
                String.toInt n

            else
                Nothing

        _ ->
            Nothing


main : Task String ()
main =
    Console.stdin
        |> Stream.lines
        |> Stream.filterMap amount
        |> Stream.map (\n -> n * 2)
        |> Stream.filter (\n -> n > 1000)
        |> Stream.fold (+) 0
        |> Task.andThen (\sum -> Console.print (String.fromInt sum))
