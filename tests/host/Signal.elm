module Main exposing (main)
import Console
import Task exposing (Task)

main : Task String ()
main =
    Task.succeed ()
        |> Task.finally
            (Console.print "started"
                |> Task.andThen (\_ -> Task.sleep 200)
                |> Task.andThen (\_ -> Console.print "finished")
            )
