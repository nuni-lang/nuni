module Main exposing (main)

import Console
import Task exposing (Task)


loop : Task String ()
loop =
    Console.readLine
        |> Task.andThen
            (\line ->
                case line of
                    Nothing ->
                        Task.succeed ()

                    Just text ->
                        Console.print text |> Task.andThen (\_ -> loop)
            )


main : Task String ()
main =
    loop
