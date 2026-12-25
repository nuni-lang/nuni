module Main exposing (main)


match : String -> String -> Int
match sep row =
    case String.split sep row of
        [ _, name, n, _ ] ->
            if name == "é" then
                Maybe.withDefault -1 (String.toInt n)

            else
                -2

        _ ->
            -3


keep : String -> String
keep row =
    case String.split "," row of
        [ _, x ] ->
            x

        _ ->
            ""


main : String
main =
    Debug.toString
        ( [ match "," ",é,42,", match "::" "a::é::1::b", match "" "aé2b", match "," "1,2,3,4,5,6,7,8,9" ]
        , keep "one,two"
        )
