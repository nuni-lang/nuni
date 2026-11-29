-- expect: reject types
-- expect-region: 53:17-53:22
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
    { a = (String.length "s75"), b = ({ a = p1, b = "s81" }).b }


v4 =
    case (B "s70") of
        A n5 ->
            []

        B s6 ->
            []

        C ->
            let
                l7 =
                    (List.length [ 4, 70 ])
            in
            (List.map (\e8 -> l7) (List.map (\e9 -> l7) []))


v10 : Int
v10 =
    case (Just ("s0" ++ "s31")) of
        Just x11 ->
            let
                l12 =
                    (x11 ++ ({ a = 14, b = "s1" }).b)
            in
            case Nothing of
                Just x13 ->
                    (String.length ({ a = 32, b = "s35" }).b)

                Nothing ->
                    ((String.length "s63") + ({ a = 70, b = "s19" }).a)

        Nothing ->
            case (A) of
                A n14 ->
                    n14

                B s15 ->
                    68

                C ->
                    21


v17 p16 =
    Nothing


v18 =
    (v3 v10 (v17 v10))
