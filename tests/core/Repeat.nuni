module Main exposing (main)


main : String
main =
    let
        long =
            "a long enough piece of text, é and 🍋, to take a view of"

        view =
            String.slice 2 40 long
    in
    Debug.toString
        [ List.map (\n -> String.repeat n "ab") [ -1, 0, 1, 2, 3, 7 ]
        , [ String.repeat 5 "", String.repeat 2 "é🍋", String.repeat 2 view, String.repeat 1 view, long ]
        , [ String.repeat 2 "x" ++ "y", String.fromInt (String.length (String.repeat 100001 "né")) ]
        ]
