module Main exposing (main)

import Process
import Task exposing (Task)


stop : Int -> Int
stop n =
    if n == 1 then
        Process.exit (Debug.log "exit" (modBy 100 (List.sum (List.range 1 50009))))

    else
        Process.exit 99


main : Task String ()
main =
    Task.defer (\_ -> Task.succeed (List.parallelMap stop (List.range 1 64)))
        |> Task.map (\_ -> ())
