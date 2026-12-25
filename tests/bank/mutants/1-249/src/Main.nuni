-- expect: reject names
-- expect-region: 34:5-34:7
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Maybe String
v2 p1 =
    Nothing


v5 p3 p4 =
    let
        l6 =
            case (B (String.fromInt 44)) of
                A n7 ->
                    (50 < (53 + 44))

                B s8 ->
                    (78 == 85)

                C ->
                    ((p4).a < (List.length []))
    in
    L6


v11 p9 p10 =
    let
        l12 =
            (List.length [ 59, 23 ])
    in
    { a = ({ a = l12, b = "s48" }).a, b = ({ a = 64, b = p9 }).b }
