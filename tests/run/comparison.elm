module Main exposing (main)


order : Order -> String
order o =
    case o of
        LT ->
            "LT"

        EQ ->
            "EQ"

        GT ->
            "GT"


bool : Bool -> String
bool b =
    if b then
        "T"

    else
        "F"


main : String
main =
    order (compare 1 2)
        ++ order (compare 2 2)
        ++ order (compare 3 2)
        ++ order (compare "apple" "apricot")
        ++ order (compare "b" "abc")
        ++ order (compare "" "a")
        ++ " "
        ++ bool (1 < 2)
        ++ bool (2 <= 2)
        ++ bool (3 > 4)
        ++ bool (5 >= 5)
        ++ bool ("a" < "b")
        ++ bool ("Z" < "a")
        ++ bool ("ab" > "a")
        ++ " "
        ++ String.fromInt (max 3 7)
        ++ String.fromInt (min -3 7)
        ++ " "
        ++ max "pear" "peach"
        ++ min "pear" "peach"
        ++ " "
        ++ bool (-9223372036854775807 < 9223372036854775807)
