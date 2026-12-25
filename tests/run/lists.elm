module Main exposing (main)


show : List Int -> String
show xs =
    case xs of
        [] ->
            "[]"

        first :: rest ->
            "[" ++ List.foldl (\x acc -> acc ++ "," ++ String.fromInt x) (String.fromInt first) rest ++ "]"


pairs : List a -> List ( a, a )
pairs xs =
    case xs of
        a :: b :: rest ->
            ( a, b ) :: pairs rest

        _ ->
            []


main : String
main =
    let
        nums =
            List.range 1 10
    in
    show (List.map (\n -> n * n) nums)
        ++ " "
        ++ show (List.filter (\n -> modBy 2 n == 0) nums)
        ++ " "
        ++ String.fromInt (List.sum nums)
        ++ " "
        ++ String.fromInt (List.length (pairs nums))
        ++ " "
        ++ show (List.reverse [ 1, 2, 3 ] ++ [ 4 ])
        ++ " "
        ++ show (List.map Tuple.first (pairs [ 5, 6, 7, 8, 9 ]))
