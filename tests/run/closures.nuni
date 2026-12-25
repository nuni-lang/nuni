module Main exposing (main)


show : List Int -> String
show xs =
    "["
        ++ List.foldr
            (\x acc ->
                if acc == "" then
                    String.fromInt x

                else
                    String.fromInt x ++ "," ++ acc
            )
            ""
            xs
        ++ "]"


main : String
main =
    let
        base =
            String.fromInt 40

        n =
            2

        greet name =
            "hi " ++ name ++ base

        adders =
            List.map (\k -> \x -> x + k * n) [ 1, 2, 3 ]

        applyAll x =
            List.map (\f -> f x) adders

        nested a =
            \b -> \c -> a ++ b ++ c

        prefix =
            nested "<"

        mixed =
            let
                k =
                    List.length [ 1, 2, 3 ]

                s =
                    "s"
            in
            \x -> s ++ String.fromInt (x + k)
    in
    greet "bo"
        ++ " "
        ++ show (applyAll 10)
        ++ " "
        ++ prefix "-" ">"
        ++ prefix "=" ">"
        ++ " "
        ++ mixed 1
