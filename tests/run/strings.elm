module Main exposing (main)

-- differences: BD9


bool : Bool -> String
bool b =
    if b then
        "T"

    else
        "F"


main : String
main =
    String.fromInt -42
        ++ "|"
        ++ String.fromInt 0
        ++ "|"
        ++ String.fromInt 9223372036854775807
        ++ "|"
        ++ ("" ++ "")
        ++ "|"
        ++ "tab:\t."
        ++ "|"
        ++ "quote:\"\\"
        ++ "|"
        ++ "\u{0041}\u{00E9}"
        ++ "|"
        ++ bool ("é" == "\u{00E9}")
        ++ bool ("a" == "A")
        ++ bool ("" == "")
        ++ "|"
        ++ String.fromInt 0x1F
        ++ "|"
        ++ """multi
line"""
