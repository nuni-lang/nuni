module Main exposing (main)

import Task exposing (Task)


fail : Int -> Int
fail n =
    case n of
        1 ->
            Debug.log "before" n

        2 ->
            Debug.todo ("first " ++ String.fromInt (List.sum (List.range 1 50000)))

        _ ->
            Debug.todo "later"


main : Task String ()
main =
    Task.defer (\_ -> Task.succeed (List.parallelMap fail (List.range 1 64)))
        |> Task.map (\_ -> ())
