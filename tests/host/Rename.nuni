module Main exposing (main)
import Task exposing (Task)
import File
import Console

main : Task String ()
main =
    File.write "source" "new"
        |> Task.andThen (\_ -> File.write "dest" "old")
        |> Task.andThen (\_ -> Task.attempt (File.rename "source" "dest\u{0000}other"))
        |> Task.andThen (\_ -> File.read "dest")
        |> Task.mapError File.errorToString
        |> Task.andThen Console.print
