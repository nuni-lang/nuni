module Main exposing (main)

-- Keep every row alive until both the outer list and its rows are complete.


row : Int -> List Int
row i =
    case modBy 3 i of
        0 -> [ i, i + 1, i + 2 ]
        1 -> [ i, i + 1, i + 2, i + 3 ]
        _ -> [ i, i + 1, i + 2, i + 3, i + 4 ]


main : String
main =
    let
        rows = List.map row (List.range 1 100000)
        size = List.foldl (\xs n -> n + List.length xs) 0 rows
        total = List.foldl (\xs n -> n + List.sum xs) 0 rows
    in
    String.fromInt size ++ " " ++ String.fromInt total
