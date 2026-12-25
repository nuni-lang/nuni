module Main exposing (main)


main : String
main =
    String.join "\n"
        [ Debug.toString 42
        , Debug.toString 1.0
        , Debug.toString "x\n\"\\\u{0000}"
        , Debug.toString '\''
        , Debug.toString True
        , Debug.toString (compare 3 2)
        , Debug.toString identity
        ]
