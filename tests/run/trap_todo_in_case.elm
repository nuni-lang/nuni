module Main exposing (main)


pick : Int -> String
pick n =
    case n of
        0 ->
            "zero"

        _ ->
            Debug.todo "not zero"


main : String
main =
    pick 0 ++ pick 1
