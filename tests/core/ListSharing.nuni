module Main exposing (main)


-- Build from either end, retaining the caller's tail.
prepend : Int -> List Int -> List Int
prepend n acc =
    if n == 0 then acc else prepend (n - 1) (n :: acc)


prefix : Int -> List Int -> List Int
prefix n suffix =
    if n == 0 then suffix else n :: prefix (n - 1) suffix


inspect : List Int -> List Int
inspect xs =
    case xs of
        [ a, b ] ->
            [ b, a ]

        x :: y :: rest ->
            (x + y) :: rest

        [ x ] ->
            [ -x ]

        [] ->
            []


main : String
main =
    let
        original = prepend 6 []
        suffix = List.drop 2 original
        left = 10 :: suffix
        longer = 11 :: left
        right = 20 :: suffix
        sibling = 12 :: left
        changed = List.map ((+) 100) suffix
        joined = prefix 3 suffix
        odd n = modBy 2 n == 1
    in
    String.join "\n"
        [ Debug.toString (changed, right, sibling)
        , Debug.toString (longer, left, suffix)
        , Debug.toString (joined, List.drop 3 joined == suffix)
        , Debug.toString (List.map inspect [ [], [ 7 ], [ 7, 8 ], joined, List.drop 5 joined ])
        , Debug.toString (List.map ((+) 1) original, List.filter odd original)
        , Debug.toString (List.append original suffix, List.reverse original, original)
        , Debug.toString (List.map ((+) 1) (prepend 5 []), List.filter odd (prepend 7 []))
        , Debug.toString (List.append (prepend 3 []) (prepend 2 []), List.reverse (prepend 4 []))
        ]
