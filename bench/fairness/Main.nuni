module Main exposing (main)

{-| Arm a one millisecond timer and start a CPU-bound sibling on the same loop.
Print elapsed milliseconds at timer delivery and at the end, then the result.
Arguments are total iterations and iterations between explicit yields.
-}

import Console
import Env
import Task exposing (Task)
import Time


work : Int -> Int -> Int
work n acc =
    if n <= 0 then
        acc

    else
        work (n - 1) (modBy 1000003 (acc * 31 + 7))


run : Int -> Int -> Int -> Task String Int
run chunk n acc =
    if n <= chunk then
        Task.succeed (work n acc)

    else
        let
            next =
                work chunk acc
        in
        Task.sleep 0 |> Task.andThen (\_ -> run chunk (n - chunk) next)


measure : Int -> Int -> Task String ()
measure n chunk =
    Task.defer
        (\_ ->
            let
                start =
                    Time.elapsed ()

                elapsed () =
                    Console.print (String.fromFloat (Time.elapsed () - start))

                compute =
                    Task.defer (\_ -> run chunk n 0)
            in
            Task.concurrent
                [ Task.sleep 1 |> Task.andThen elapsed |> Task.map (\_ -> 0)
                , compute
                ]
                |> Task.andThen
                    (\results ->
                        elapsed () |> Task.andThen (\_ -> Console.print (String.fromInt (List.sum results)))
                    )
        )


main : Task String ()
main =
    case List.filterMap String.toInt Env.arguments of
        [ n, chunk ] ->
            measure n (max 1 chunk)

        _ ->
            Task.fail "expected total iterations and chunk size"
