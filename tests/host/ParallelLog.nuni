module Main exposing (main)

import Task exposing (Task)


log : Int -> Int
log n =
    let
        start =
            Debug.log "start" n

        cost =
            if modBy 4 n == 1 then
                50000

            else
                n
    in
    Debug.log "end" (start + List.length (List.range 1 cost) - cost)


main : Task String ()
main =
    Task.defer (\_ -> Task.succeed (List.parallelMap log (List.range 1 16)))
        |> Task.map (\_ -> ())
