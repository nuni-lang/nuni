-- expect: reject patterns
-- expect-region: 50:17-50:22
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
    case (Just "s23") of
        Just x3 ->
            if (not (not False)) then
                (List.map (\e4 -> e4) (5 :: []))

            else
                [ (List.length []), (55 + 82) ]

        Nothing ->
            case (Just "s30") of
                Just x5 ->
                    (List.map (\e6 -> 48) [])

                Nothing ->
                    []


v7 : U
v7 =
    C


v10 : U -> List Int -> U
v10 p8 p9 =
    case p8 of
        A n11 ->
            case v7 of
                A n13 ->
                    (B ({ a = n11, b = "s20" }).b)

                B s14 ->
                    (A 6)

                B s14 ->
                    (A 98)

                C ->
                    (A 98)

        B s12 ->
            (B s12)

        C ->
            let
                l15 =
                    (v2 (True && True))
            in
            case (Just "s90") of
                Just x16 ->
                    v7

                Nothing ->
                    C


v17 =
    45


v20 : String -> String -> String
v20 p18 p19 =
    "s84"
