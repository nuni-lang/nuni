-- expect: reject types
-- expect-region: 18:8-18:11
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    (A "x")


v3 : U -> Bool
v3 p2 =
    ((List.length []) == (String.length "s55"))


v4 : Maybe String
v4 =
    (Just "s55")


v5 : Bool
v5 =
    let
        l6 =
            [ 91, 23 ]
    in
    if (not (not True)) then
        (87 == (5 + 76))

    else
        if (v3 (A 58)) then
            case C of
                A n7 ->
                    (n7 < n7)

                B s8 ->
                    ((78 == 64) && (v3 v1))

                C ->
                    (v3 (B "s47"))

        else
            True
