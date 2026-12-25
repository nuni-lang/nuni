module Main exposing (main)


main : String
main =
    let
        n = 1000000
        a = List.range 0 (n - 1)
        b = List.push (n - 1) (List.range 0 (n - 2))
        c = List.set 0 -1 b
    in
    Debug.toString
        ( a == b
        , List.foldl (+) 0 a
        , (List.get 0 b, List.get 0 c, List.get (n - 1) c)
        )
