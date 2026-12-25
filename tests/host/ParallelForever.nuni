module Main exposing (main)

import Task exposing (Task)


forever : Int -> Int
forever n =
    forever (n + 1)


stop : Int -> Int
stop n =
    if n == 1 then
        Debug.todo ("stop " ++ String.fromInt (List.length (List.range 1 50000)))

    else
        forever n


main : Task String ()
main =
    Task.defer (\_ -> Task.succeed (List.parallelMap stop (List.range 1 64)))
        |> Task.map (\_ -> ())
