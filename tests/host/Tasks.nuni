module Main exposing (main)

-- What runs, in which order, and what is cleaned up.

import Console
import Task exposing (Task)


say : String -> Task x ()
say =
    Console.print


after : Float -> a -> Task x a
after ms a =
    Task.sleep ms |> Task.map (\_ -> a)


then_ : Task x b -> Task x a -> Task x b
then_ next =
    Task.andThen (\_ -> next)


show : Task x a -> Task y ()
show task =
    Task.attempt task |> Task.andThen (\r -> say (Debug.toString r))


{-| Long enough to fill a stack, were it on one. -}
count : Int -> Task x Int
count n =
    if n == 0 then
        Task.succeed 0

    else
        Task.succeed (n - 1) |> Task.andThen count


failing : Int -> Task Int ()
failing n =
    if n == 0 then
        Task.succeed ()

    else
        Task.fail (n - 1) |> Task.onError failing


scoped : String -> Task x a -> Task x a
scoped name task =
    Task.bracket (say ("open " ++ name)) (\_ -> say ("close " ++ name)) (\_ -> task)


unusedLet : Task x ()
unusedLet =
    Task.defer
        (\_ ->
            let
                _ =
                    Debug.log "first" 1

                unused =
                    Debug.log "second" 2
            in
            say "body"
        )


main : Task String ()
main =
    show (count 1000000)
        |> then_ (show (failing 1000000))
        |> then_ (show (Task.sequence [ after 2 1, after 1 2, Task.succeed 3 ]))
        |> then_ (show (Task.concurrent []))
        |> then_ (show (Task.concurrent (List.map (\n -> after (toFloat (modBy 7 n)) n) (List.range 1 20))))
        |> then_ (show (Task.concurrent (List.repeat 20000 (after 1 1)) |> Task.map List.sum))
        |> then_ (show (Task.concurrent [ after 1 "a", scoped "x" (after 5000 "b"), Task.sleep 5 |> then_ (Task.fail "bad"), scoped "y" (after 5000 "c") ]))
        |> then_ (show (Task.race (after 5000 "slow" |> scoped "slow") [ after 5 "fast" |> scoped "fast" ]))
        |> then_ (show (Task.race (Task.fail "first") [ after 1 "second" ]))
        -- Cleanups run the inner one first, and one that waits is waited for.
        |> then_ (show (Task.timeout 5 (scoped "outer" (Task.bracket (say "get") (\_ -> Task.sleep 20 |> then_ (say "late")) (\_ -> scoped "inner" (Task.sleep 5000))))))
        -- Cancelling reaches groups in groups.
        |> then_ (show (Task.timeout 5 (Task.concurrent [ Task.concurrent [ scoped "deep" (after 5000 1) ], Task.race (scoped "raced" (after 5000 [ 2 ])) [] ])))
        -- Getting is not interrupted, so what is got is given back.
        |> then_ (show (Task.timeout 5 (Task.bracket (after 20 "got") (\r -> say ("back " ++ r)) (\_ -> after 5000 ()))))
        -- A group in a cleanup.
        |> then_ (show (Task.timeout 5 (Task.finally (Task.concurrent [ after 3 1, after 1 2 ] |> Task.andThen (\l -> say (Debug.toString l))) (after 5000 ()))))
        |> then_ (show (Task.fail 1 |> Task.finally (say "last") |> Task.mapError (\n -> n + 1)))
        -- A task run twice works twice.
        |> then_ (let twice = say "again" in twice |> then_ twice)
        |> then_ unusedLet
        |> then_ (scoped "main" (Task.fail "the end"))
