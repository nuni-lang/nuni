-- expect: reject types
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
    case Nothing of
        Just x2 ->
            "s13"

        Nothing ->
            case (A (List.length [])) of
                A n3 ->
                    "s51"

                B s4 ->
                    "s72"

                C ->
                    (String.fromInt (List.length []))


v5 =
    { a = 90, b = (String.fromInt 12) }


v7 : String -> bool
v7 p6 =
    ((String.length "s83") == (String.length "s57"))


v9 : Bool -> U
v9 p8 =
    (B "s49")


v10 =
    let
        l11 =
            (B (v1 ++ v1))
    in
    (v9 (79 < 71))


v12 : R
v12 =
    { a = (List.length []), b = ("s24" ++ v1) }


v15 p13 p14 =
    case (Just "s22") of
        Just x16 ->
            if False then
                ((v5).a :: [])

            else
                []

        Nothing ->
            (38 :: [ 8, 20 ])
