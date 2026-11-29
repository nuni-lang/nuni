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


v2 : Bool -> List Int
v2 p1 =
    []


v3 : U
v3 =
    (A 38)


v4 : Bool
v4 =
    (({ a = 77, b = "s7" }).a < (41 + 4))


v6 : String -> U
v6 p5 =
    C


v9 : U -> Bool -> Bool
p7 v9 p8 =
    if False then
        p8

    else
        (not v4)


v12 : List Int -> Int -> U
v12 p10 p11 =
    case C of
        A n13 ->
            C

        B s14 ->
            case v3 of
                A n15 ->
                    v3

                B s16 ->
                    v3

                C ->
                    v3

        C ->
            case (B ({ a = 25, b = "s40" }).b) of
                A n17 ->
                    (v6 "s45")

                B s18 ->
                    C

                C ->
                    v3


v21 : R -> String -> Maybe String
v21 p19 p20 =
    let
        l22 =
            (v2 (v9 C False))
    in
    if v4 then
        (Just (p20 ++ p20))

    else
        (Just (p19).b)
