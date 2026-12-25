module Main exposing (main)
import Task exposing (Task)
import Console

next t =
    Task.andThen (\_ -> t)

main : Task String ()
main =
    Task.timeout 3
        (Task.bracket (Task.sleep 40)
            (\_ -> Console.print "released")
            (\_ -> Console.print "used after cancel")
        )
        |> next (Task.timeout 3
            (Task.finally (Task.sleep 40 |> next (Console.print "clean")) (Task.succeed ())
                |> next (Console.print "continued after cancel")
            ))
        |> next (Console.print "done")
