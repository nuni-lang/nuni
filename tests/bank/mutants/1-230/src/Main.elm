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


v1 =
    (Just ("s80" ++ "s16"))


v2 =
    let
        l3 =
            case v1 of
                Just x4 ->
                    { a a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = "s28" }
    in
    case (A (List.length [])) of
        A n5 ->
            case (B ({ a = n5, b = "s85" }).b) of
                A n7 ->
                    l3

                B s8 ->
                    l3

                C ->
                    { l3 | a = (List.length []) }

        B s6 ->
            { a = ({ a = 21, b = "s41" }).a, b = (String.fromInt 40) }

        C ->
            case v1 of
                Just x9 ->
                    { a = (36 + 92), b = (String.fromInt 7) }

                Nothing ->
                    l3


v11 : Bool -> U
v11 p10 =
    (A (List.length []))


v14 p12 p13 =
    77
