module Main exposing (main)


main : String
main =
    let
        words =
            List.map String.fromInt (List.range 1 6)

        long =
            "a piece long enough to be a view é🍋 of its text"

        -- a list of two blocks
        parts =
            String.slice 1 47 long :: String.slice 2 46 long :: words
    in
    Debug.toString
        [ List.map (\sep -> String.join sep words) [ "", ",", " é🍋 " ]
        , [ String.join "," [], String.join "," [ "" ], String.join "," [ "", "" ], String.join "," [ long ] ]
        , [ String.join "-" parts, String.concat (parts ++ words), String.concat [] ]
        , [ String.join long parts ++ "!", String.join ", " (List.filter (\w -> w /= "3") words) ]
        , [ String.fromInt (String.length (String.join "é" (List.map String.fromInt (List.range 1 100000)))) ]
        ]
