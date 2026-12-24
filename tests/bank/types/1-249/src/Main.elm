-- expect: reject types
-- expect-region: 29:36-29:37
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    []


v4 p2 p3 =
    let
        l5 =
            case (B (String.fromInt 44)) of
                A n6 ->
                    (50 < (53 + 44))

                B s7 ->
                    ((59 == 78) && 1)

                C ->
                    False
    in
    False


v8 : Maybe String
v8 =
    (Just (String.fromInt 77))


v9 : List Int
v9 =
    v1
