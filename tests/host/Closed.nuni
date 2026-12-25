module Main exposing (main)

{-| A sink used after what kept it open has closed it, when another file may have its number. -}

import Bytes exposing (Bytes)
import Cell
import Console
import File
import Sink exposing (Sink)
import Task exposing (Task)


main : Task String ()
main =
    Cell.new Nothing
        |> Task.andThen
            (\kept ->
                Sink.open (File.sink "first") (\sink -> Cell.update (\_ -> ( Just sink, () )) kept)
                    |> Task.mapError File.errorToString
                    |> Task.andThen (\_ -> Cell.read kept)
                    |> Task.andThen
                        (\old ->
                            Sink.mapError File.errorToString (File.sink "second") |> (\second -> Sink.open second (check old))
                        )
            )
        |> Task.andThen (\_ -> File.read "second" |> Task.mapError File.errorToString)
        |> Task.andThen Console.print


check : Maybe (Sink File.Error Bytes) -> Sink String Bytes -> Task String ()
check old current =
    case old of
        Nothing ->
            Task.fail "expected a sink"

        Just sink ->
            Sink.write (Bytes.fromString "stale") sink
                |> Task.attempt
                |> Task.andThen
                    (\result ->
                        if result == Ok () then
                            Task.fail "expected a closed sink"

                        else
                            Sink.write (Bytes.fromString "ok") current
                    )
