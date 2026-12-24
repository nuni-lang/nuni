module Main exposing (main)


main : String
main =
    if (\x -> x + 1) == (\x -> x + 2) then
        "same"

    else
        "different"
