-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    (66 + (List.length []))


v6 p4 p5 =
    (List.map (\e7 -> 18) (82 :: []))


v9 : List Int -> Int
v9 p8 =
    if ((v3 ) { a = 83, b = "s36" } False) < ({ a = 37, b = "s99" }).a) then
        if True then
            case C of
                A n10 ->
                    n10

                B s11 ->
                    (v3 { a = 80, b = s11 } (not True))

                C ->
                    47

        else
            (v3 { a = 97, b = "s50" } (False && True))

    else
        ({ a = 62, b = "s17" }).a


v13 : Int -> Int
v13 p12 =
    (List.length (List.map (\e14 -> p12) []))
