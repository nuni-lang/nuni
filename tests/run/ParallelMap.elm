module Main exposing (main)

import Dict


type Item
    = Missing
    | Row String (List Int)


table : List Item
table =
    List.parallelMap (\n -> Row (String.fromInt n) (List.range 1 n)) [ 2, 4, 6 ]


-- The initializer calls into its own recursive group without needing itself.
recursive : List Int
recursive =
    List.parallelMap lookup [ 1, 2, 3 ]


lookup : Int -> Int
lookup n =
    if n == 0 then
        List.sum recursive

    else
        n * n


values : Item -> List Int
values item =
    case item of
        Missing ->
            []

        Row _ xs ->
            xs


offset : Int -> Int -> Int
offset n x =
    n + x


main : String
main =
    let
        numbers =
            List.range 1 100

        points =
            [ { x = 1, y = 2 }, { x = 3, y = 4 }, { x = 5, y = 6 } ]

        shift p =
            { p | x = p.x + p.y }

        rows =
            List.parallelMap values (Missing :: table)

        dict =
            Dict.fromList [ ( "a", rows ), ( "b", List.drop 2 rows ) ]

        functions =
            List.parallelMap offset [ 1, 3, 5 ]
    in
    String.join "\n"
        [ Debug.toString (List.parallelMap lookup [])
        , Debug.toString (List.parallelMap lookup [ 0 ])
        , Debug.toString (List.parallelMap (\n -> n * n) numbers |> List.sum)
        , Debug.toString (List.parallelMap (\x -> x / 2) [ 0.5, -3.0, 8.5 ])
        , String.fromList (List.parallelMap Char.toUpper [ 'a', 'b', '!', 'λ', '🌳' ])
        , Debug.toString (List.parallelMap shift points |> List.map (\p -> ( p.x, p.y )))
        , Debug.toString (List.parallelMap (\( x, y ) -> y ++ x) [ ( "a", "b" ), ( "c", "d" ) ])
        , Debug.toString (List.parallelMap String.reverse [ "hello", "", "ø!" ])
        , Debug.toString (List.parallelMap (List.parallelMap (offset 10)) rows)
        , Debug.toString (List.parallelMap (Dict.get "a") [ dict, Dict.remove "a" dict, dict ])
        , Debug.toString (List.parallelMap (\f -> f 7) (lookup :: functions))
        , Debug.toString (List.parallelMap (\n -> \x -> x * n) recursive |> List.map (\f -> f 3))
        ]
