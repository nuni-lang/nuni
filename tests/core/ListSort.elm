module Main exposing (main)

import Bitwise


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


checkSharedRows : Bool
checkSharedRows =
    let
        suffix = List.map row (List.range 7 21)
        original = List.map row (List.range 1 6) ++ suffix
        shared = List.drop 2 original
        expected = [ 4, 7, 10, 13, 16, 19, 5, 8, 11, 14, 17, 20, 3, 6, 9, 12, 15, 18, 21 ]
    in
    List.sortBy .key shared == List.map row expected
        && shared == List.map row (List.range 3 21)
        && original == List.map row (List.range 1 21)
        && suffix == List.map row (List.range 7 21)


checkIntKeys : Bool
checkIntKeys =
    let
        lo = Bitwise.shiftLeftBy 63 1
        hi = lo - 1
        mixed = [ 0, hi, -1, lo, 256, -256, hi, lo, 255, -257 ]
        long = List.range -2048 2048
    in
    List.sort mixed == [ lo, lo, -257, -256, -1, 0, 255, 256, hi, hi ]
        && List.sortBy identity (List.take 0 mixed) == []
        && List.sortBy identity [ lo ] == [ lo ]
        && List.sortBy identity [ 2, -1, 2 ] == [ -1, 2, 2 ]
        && List.sort (List.reverse long) == long
        && List.sortBy (\n -> -n) [ 1, 3, 2 ] == [ 3, 2, 1 ]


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
        , Debug.toString checkSharedRows
        , Debug.toString checkIntKeys
        , Debug.toString (List.sortBy Tuple.first pairs)
        , Debug.toString (List.sortBy Tuple.first [ ( 3, "x" ), ( 2, "a" ), ( 2, "b" ), ( 1, "y" ) ])
        , Debug.toString (List.sort shared, List.take 5 shared, List.take 5 original)
        , Debug.toString (List.sort [ "z", "aa", "a", "z", "b" ])
        ]
