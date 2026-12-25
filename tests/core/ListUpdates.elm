module Main exposing (main)

import Dict


global : List Int
global =
    [ 1, 2, 3 ]


main : String
main =
    let
        a = List.map (\i -> i * i) (List.range 0 3)
        b = List.set 2 42 a
        c = List.push 16 a
        d = List.append a a
        words = List.map String.fromInt a
        floats = [ -0.25, 1.5 ]
        fns = [ identity, negate ]
        dict ks = Dict.fromList (List.map (\k -> (k, k)) ks)
        nested xs = [ Just { x = List.repeat 2 (dict xs) } ]
    in
    String.join "\n"
        [ Debug.toString (List.isEmpty (List.range 0 -1), List.length [])
        , Debug.toString (a, b, c)
        , Debug.toString (d, List.indexedMap Tuple.pair words)
        , Debug.toString (List.get -1 a, List.get 2 b, List.get 4 a)
        , Debug.toString (List.set 4 8 a == a, List.set -1 8 a == a, a /= c)
        , Debug.toString (List.take 2 (List.drop 1 a), List.take 8 (List.drop -1 a), List.take -1 a)
        , Debug.toString (List.indexedMap (+) a, List.filter (\x -> x > 1) a)
        , Debug.toString (List.foldl (::) [] a, List.foldr (::) [] a)
        , Debug.toString (List.push 4 global, List.set 0 5 global, global)
        , Debug.toString (List.set 1 "new" words, List.push "last" words, words)
        , Debug.toString (List.set 0 1.25 floats, List.get 1 floats)
        , Debug.toString (List.map (\f -> f 3) fns, List.repeat 2 (Just True))
        , Debug.toString ([ [], a ], [ LT, GT ])
        , Debug.toString (nested [1,2,3,4] == nested [4,3,2,1], nested [1] /= nested [2])
        ]
