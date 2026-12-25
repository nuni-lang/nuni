-- expect: reject types
-- expect-region: 18:17-18:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> List Int -> R
v3 p1 p2 =
    { a = (48 + "x"), b = (String.fromInt 23) }


v5 : List Int -> U
v5 p4 =
    (B "s32")


v8 p6 p7 =
    [ ({ p7 | a = 53 }).a, 97 ]


v11 p9 p10 =
    "s80"


v12 : Bool
v12 =
    let
        l13 =
            if (53 == 19) then
                (String.fromInt 59)

            else
                (v11 (A 98) (Just "s50"))
    in
    (not True)
