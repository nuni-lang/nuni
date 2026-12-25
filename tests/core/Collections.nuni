module Main exposing (main)

import Dict
import Set


ints : List Int -> String
ints ns =
    String.join "," (List.map String.fromInt ns)


main : String
main =
    let
        xs =
            [ 2, 1, 3 ]

        pairs =
            [ ( 1, "a" ), ( 0, "b" ), ( 1, "c" ), ( 0, "d" ) ]

        dict =
            Dict.fromList pairs |> Dict.insert 2 "e" |> Dict.remove 0
    in
    String.join "\n"
        [ ints (List.map2 (+) xs [ 3, 2 ])
        , ints (List.map3 (\a b c -> a + b * c) xs xs xs)
        , ints (List.map4 (\a b c d -> a + b + c + d) xs xs [ 4 ] xs)
        , ints (List.map5 (\a b c d e -> a + b + c + d + e) xs xs xs xs xs)
        , ints (List.sortWith (\a b -> compare b a) xs)
        , String.concat (List.map Tuple.second (List.sortBy Tuple.first pairs))
        , String.concat (Dict.values dict)
        , ints (Set.toList (Set.fromList (xs ++ xs)))
        , ints (List.take 2 (List.range 1 10))
        , ints (List.range (2 ^ 63) (2 ^ 63))
        , Result.withDefault "bad" (Result.map String.fromInt (Ok 42))
        ]
