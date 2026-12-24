module Main exposing (main)

-- differences: surrogate


classify : String -> String
classify s =
    case s of
        "😀" ->
            "emoji"

        "\u{FFFF}" ->
            "ffff"

        _ ->
            "other"


main : String
main =
    classify "\u{1F600}"
        ++ " "
        ++ classify "\u{FFFF}"
        ++ " "
        ++ classify "\u{D83D}\u{DE00}"
        ++ " "
        ++ classify "x"
        ++ " "
        ++ "\u{FFFF}"
        ++ "😀"
