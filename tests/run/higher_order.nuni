module Main exposing (main)


add : Int -> Int -> Int
add a b =
    a + b


twice : (a -> a) -> a -> a
twice f x =
    f (f x)


main : String
main =
    let
        add5 =
            add 5

        id x =
            x

        counter =
            List.foldl (\_ n -> n + 1) 0
    in
    String.fromInt (twice add5 1)
        ++ " "
        ++ String.fromInt ((add 1 >> (*) 2) 3)
        ++ " "
        ++ id "poly"
        ++ String.fromInt (id 7)
        ++ " "
        ++ String.fromInt ([ 1, 2, 3 ] |> List.map (add 10) |> List.foldl (+) 0)
        ++ " "
        ++ String.fromInt (counter [ "a", "b" ])
