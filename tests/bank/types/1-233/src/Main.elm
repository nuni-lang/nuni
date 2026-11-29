-- expect: reject types
-- expect-region: 21:17-21:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    Nothing


v3 =
    { a = (60 + "x"), b = ({ a = 65, b = "s21" }).b }


v4 : List Int
v4 =
    []


v7 p5 p6 =
    let
        l8 =
            case (B (String.fromInt 44)) of
                A n9 ->
                    (50 < (53 + 44))

                B s10 ->
                    (78 == 85)

                C ->
                    ((v3).a < (List.length []))
    in
    l8
