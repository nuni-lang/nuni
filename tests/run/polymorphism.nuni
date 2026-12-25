module Main exposing (main)


pair : a -> ( a, a )
pair x =
    ( x, x )


count : List a -> Int
count xs =
    let
        go acc rest =
            case rest of
                [] ->
                    acc

                _ :: more ->
                    go (acc + 1) more
    in
    go 0 xs


check : Bool -> String
check b =
    if b then
        "T"

    else
        "F"


main : String
main =
    let
        empty =
            []

        twice f x =
            f (f x)

        n =
            2

        len xs =
            case xs of
                [] ->
                    0

                _ :: rest ->
                    1 + len rest
    in
    String.fromInt (count (1 :: empty))
        ++ String.fromInt (count ("a" :: "b" :: empty))
        ++ String.fromInt (twice (\k -> k * 3) n)
        ++ twice (\s -> s ++ "!") "hi"
        ++ String.fromInt (len [ 1, 2, 3 ] + len [ "x" ])
        ++ String.fromInt (List.length [])
        ++ check ([] == [])
        ++ check (Tuple.first (pair [ Just 1 ]) == [ Just 1 ])
        ++ check (Tuple.first (pair "x") < Tuple.second (pair "y"))
