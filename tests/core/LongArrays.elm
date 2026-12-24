module Main exposing (main)

import Array


main : String
main =
    let
        n = 100000
        a = Array.initialize n identity
        b = Array.fromList (List.range 0 (n - 1))
        c = Array.set 0 -1 b
    in
    Debug.toString
        ( a == b
        , Array.foldl (+) 0 a
        , (Array.get 0 b, Array.get 0 c, Array.get (n - 1) c)
        )
