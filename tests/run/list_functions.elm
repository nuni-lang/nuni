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


bool : Bool -> String
bool b =
    if b then
        "T"

    else
        "F"


main : String
main =
    let
        xs =
            List.range 1 10
    in
    show (List.take 3 xs)
        ++ " "
        ++ show (List.drop 8 xs)
        ++ " "
        ++ show (List.concat [ [ 1 ], [], [ 2, 3 ] ])
        ++ " "
        ++ String.fromInt (List.product (List.range 1 5))
        ++ " "
        ++ bool (List.member 4 xs)
        ++ bool (List.member 11 xs)
        ++ bool (List.all (\x -> x > 0) xs)
        ++ bool (List.any (\x -> x > 9) xs)
        ++ " "
        ++ show (List.range 3 1)
        ++ " "
        ++ String.fromInt (List.length [])
        ++ " "
        ++ show (List.repeat 3 7)
        ++ " "
        ++ show (List.concatMap (\x -> [ x, x * 10 ]) [ 1, 2 ])
        ++ " "
        ++ bool (xs == List.range 1 10)
        ++ bool ([ 1, 2 ] == [ 1, 3 ])
