module Main exposing (main)


grow : String -> Int -> String
grow s n =
    if n == 0 then
        s

    else
        grow (s ++ s) (n - 1)


main : String
main =
    if grow "ab" 40 == "" then
        "empty"

    else
        "full"
