module Main exposing (main)

import Console
import File
import Stream
import Task exposing (Task)


main : Task String ()
main =
    File.withOutput "first" File.errorToString
        (\old ->
            Stream.closeOutput old
                |> Task.andThen (\_ -> File.withOutput "second" File.errorToString (check old))
        )
        |> Task.andThen (\_ -> File.read "second" |> Task.mapError File.errorToString)
        |> Task.andThen Console.print


check : Stream.Output -> Stream.Output -> Task String ()
check old current =
    Stream.writeString "stale" old
        |> Task.attempt
        |> Task.andThen
            (\result ->
                case result of
                    Err Stream.Closed ->
                        Stream.closeOutput old
                            |> Task.andThen (\_ -> Stream.writeString "ok" current)
                            |> Task.mapError Stream.errorToString

                    _ ->
                        Task.fail "expected a closed stream"
            )
