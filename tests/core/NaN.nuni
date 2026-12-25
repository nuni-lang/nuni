module Main exposing (main)

main : String
main =
    let
        n = 0 / 0
    in
    Debug.toString
        ( [ n == n, [n] == [n], Just n /= Just n, { x = n } == { x = n } ]
        , [ compare (1, n) (1, n), compare [n] [n], compare [0] [n] ]
        )
