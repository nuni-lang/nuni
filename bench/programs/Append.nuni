module Main exposing (main)

-- Build a string one field at a time, appending a separator and a dynamic value.


build : Int -> String -> String
build n text =
    if n == 0 then
        text

    else
        build (n - 1) (text ++ ":" ++ (if modBy 2 n == 0 then "apple" else "pear"))


main : String
main =
    build 2000000 ""
        |> String.length
        |> String.fromInt
