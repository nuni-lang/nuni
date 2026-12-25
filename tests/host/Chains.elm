module Main exposing (main)

import Console
import Task exposing (Task)


chain : Int -> (Task String Int -> Task String Int) -> Task String Int -> Task String Int
chain n wrap task =
    if n == 0 then
        task

    else
        chain (n - 1) wrap (wrap task)


main : Task String ()
main =
    Task.defer
        (\_ ->
            let
                mapped =
                    chain 100000 (Task.map ((+) 1)) (Task.succeed 0)

                bound =
                    chain 100000 (Task.andThen (\n -> Task.succeed (n + 1))) (Task.succeed 0)
            in
            -- On failure the second chain is dropped without running.
            Task.map2 (+) (Task.fail "skip") (chain 100000 (Task.map ((+) 1)) (Task.succeed 0))
                |> Task.onError (\_ -> Task.map2 (+) mapped bound)
        )
        |> Task.andThen (\n -> Console.print (String.fromInt n))
