module Main exposing (main)


type alias Row =
    { key : Int, name : String, position : Int }


row : Int -> Row
row i =
    { key = modBy 3 (i * 7 + 2), name = String.fromInt i, position = i }


check : Int -> Bool
check n =
    let
        numbers = List.range 1 n
        rows = List.map row numbers
        group k = List.filter (\r -> r.key == k) rows
        equal = List.repeat n 7
    in
    List.sort numbers == numbers
        && List.sort (List.reverse numbers) == numbers
        && List.sort equal == equal
        && List.sortWith (\_ _ -> EQ) rows == rows
        && List.sortBy .key rows == group 0 ++ group 1 ++ group 2
        && List.sortWith (\a b -> compare b.key a.key) rows == group 2 ++ group 1 ++ group 0
        && rows == List.map row numbers


main : String
main =
    let
        lengths = [ 0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129 ]
        original = List.range 1 25
        shared = 9 :: 2 :: 8 :: List.drop 3 original
        pairs = [ ( 2, "a" ), ( 1, "b" ), ( 2, "c" ), ( 1, "d" ), ( 2, "e" ) ]
    in
    String.join "\n"
        [ Debug.toString (List.filter (\n -> not (check n)) lengths)
        , Debug.toString (List.sortBy Tuple.first pairs)
        , Debug.toString (List.sortBy Tuple.first [ ( 3, "x" ), ( 2, "a" ), ( 2, "b" ), ( 1, "y" ) ])
        , Debug.toString (List.sort shared, List.take 5 shared, List.take 5 original)
        , Debug.toString (List.sort [ "z", "aa", "a", "z", "b" ])
        ]
