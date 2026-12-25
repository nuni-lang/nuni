module Main exposing (main)

import Console
import Process
import Task exposing (Task)
import Time


{-| What the shell started keeps its output open after the shell is gone.
-}
main : Task String ()
main =
    let
        start =
            Time.elapsed ()
    in
    Process.run "/bin/sh" [ "-c", "sleep 5; echo done" ]
        |> Task.mapError Process.errorToString
        |> Task.timeout 50
        |> Task.andThen
            (\result ->
                Console.print
                    (if result == Nothing && Time.elapsed () - start < 3000 then
                        "stopped in time"

                     else
                        "waited"
                    )
            )
