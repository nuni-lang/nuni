module Main exposing (main)

-- A String main runs during initialization. Send these shapes through workers too.

import Console
import Dict
import Task exposing (Task)


type alias Point =
    { x : Int, y : Float, mark : Char }


type Entry
    = Empty
    | Label String


label : Point -> Entry
label p =
    if modBy 7 p.x == 0 then
        Empty

    else
        Label (String.fromChar p.mark ++ String.fromFloat p.y)


text : Entry -> String
text entry =
    case entry of
        Empty ->
            "-"

        Label s ->
            s


appendTo : String -> String -> String
appendTo prefix suffix =
    prefix ++ suffix


render : List Int -> String
render xs =
    let
        ys =
            List.parallelMap (\n -> toFloat n / 2) xs

        letters =
            List.parallelMap (\y -> Char.fromCode (97 + modBy 26 (floor y))) ys

        points =
            List.map3 Point xs ys (List.parallelMap Char.toUpper letters)

        labels =
            List.parallelMap label points |> List.parallelMap text

        functions =
            List.parallelMap appendTo labels

        entries =
            List.parallelMap (\f -> f "!") functions
                |> List.map2 Tuple.pair xs
                |> List.parallelMap (\( i, s ) -> Dict.singleton i s)

        rows =
            List.parallelMap Dict.values entries
    in
    "[" ++ String.join " " (List.parallelMap String.concat rows) ++ "]"


main : Task String ()
main =
    Task.defer
        (\_ ->
            Console.print (String.join "\n" [ render [], render [ 9 ], render (List.range 1 64) ])
        )
