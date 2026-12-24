module Main exposing (main)

import Array exposing (Array)
import Dict


global : Array Int
global =
    Array.fromList [ 1, 2, 3 ]


main : String
main =
    let
        a = Array.initialize 4 (\i -> i * i)
        b = Array.set 2 42 a
        c = Array.push 16 a
        d = Array.append a a
        words = Array.map String.fromInt a
        floats = Array.fromList [ -0.25, 1.5 ]
        fns = Array.fromList [ identity, negate ]
        dict ks = Dict.fromList (List.map (\k -> (k, k)) ks)
        nested xs = [ Just { x = Array.repeat 2 (dict xs) } ]
    in
    String.join "\n"
        [ Debug.toString (Array.isEmpty (Array.initialize -1 identity), Array.length Array.empty)
        , Debug.toString (a, b, c)
        , Debug.toString (Array.toList d, Array.toIndexedList words)
        , Debug.toString (Array.get -1 a, Array.get 2 b, Array.get 4 a)
        , Debug.toString (Array.set 4 8 a == a, Array.set -1 8 a == a, a /= c)
        , Debug.toString (Array.slice -3 -1 a, Array.slice -20 8 a, Array.slice 2 1 a)
        , Debug.toString (Array.indexedMap (+) a, Array.filter (\x -> x > 1) a)
        , Debug.toString (Array.foldl (::) [] a, Array.foldr (::) [] a)
        , Debug.toString (Array.push 4 global, Array.set 0 5 global, global)
        , Debug.toString (Array.set 1 "new" words, Array.push "last" words, words)
        , Debug.toString (Array.set 0 1.25 floats, Array.get 1 floats)
        , Debug.toString (Array.map (\f -> f 3) fns, Array.repeat 2 (Just True))
        , Debug.toString (Array.fromList [ Array.empty, a ], Array.fromList [ LT, GT ])
        , Debug.toString (nested [1,2,3,4] == nested [4,3,2,1], nested [1] /= nested [2])
        ]
