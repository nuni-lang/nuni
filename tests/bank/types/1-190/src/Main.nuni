-- expect: reject types
-- expect-region: 48:33-48:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> String -> Maybe String
v3 p1 p2 =
    (Just ({ a = 75, b = "s95" }).b)


v5 p4 =
    case C of
        A n6 ->
            (B ({ a = 73, b = "s87" }).b)

        B s7 ->
            let
                l8 =
                    (B "s11")
            in
            case Nothing of
                Just x9 ->
                    l8

                Nothing ->
                    C

        C ->
            case Nothing of
                Just x10 ->
                    (B "s71")

                Nothing ->
                    p4


v11 =
    (Just (String.fromInt (25 + "x")))
