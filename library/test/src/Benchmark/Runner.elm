module Benchmark.Runner exposing (run)

{-| The program `elmx bench` makes of a project's benchmarks.

@docs run

-}

import Benchmark.Case exposing (Benchmark(..))
import Console
import Env
import Json.Encode as Encode
import Task exposing (Task)
import Time


{-| Measures the benchmarks in order, those whose names contain the first argument. Each writes a line, which
begins with a character that sets it apart from what the benchmarks write: its names, and the
nanoseconds a call took in each of the samples, from the shortest to the longest.
-}
run : List ( String, Benchmark ) -> Task String ()
run benchmarks =
    let
        wanted =
            Maybe.withDefault "" (List.head Env.arguments)
    in
    List.concatMap (\( home, benchmark ) -> cases [ home ] benchmark) benchmarks
        |> List.map (\( names, body ) -> ( List.reverse names, body ))
        |> List.filter (\( names, _ ) -> String.contains wanted (String.join " " names))
        |> List.map measure
        |> Task.sequence
        |> Task.map (\_ -> ())


cases : List String -> Benchmark -> List ( List String, () -> Int )
cases names benchmark =
    case benchmark of
        Case name body ->
            [ ( name :: names, body ) ]

        Group name benchmarks ->
            List.concatMap (cases (name :: names)) benchmarks


measure : ( List String, () -> Int ) -> Task String ()
measure ( names, body ) =
    Task.defer
        (\_ ->
            let
                calls =
                    enough 1 body

                samples =
                    List.map (\_ -> 1000000 * time calls body / toFloat calls) (List.range 1 40)
            in
            Encode.object
                [ ( "names", Encode.list Encode.string names )
                , ( "calls", Encode.int calls )
                , ( "samples", Encode.list Encode.float (List.sort samples) )
                ]
                |> Encode.encode 0
                |> String.append "\u{001E}"
                |> Console.print
        )


{-| How many calls take 5 milliseconds.
-}
enough : Int -> (() -> Int) -> Int
enough calls body =
    if time calls body >= 5 then
        calls

    else
        enough (calls * 2) body


time : Int -> (() -> Int) -> Float
time calls body =
    let
        start =
            Time.elapsed ()

        _ =
            repeat calls body 0
    in
    Time.elapsed () - start


repeat : Int -> (() -> Int) -> Int -> Int
repeat calls body sum =
    if calls == 0 then
        sum

    else
        repeat (calls - 1) body (sum + body ())
