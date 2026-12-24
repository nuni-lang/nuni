-- expect: reject types
-- expect-region: 32:33-32:34
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> String
v2 p1 =
    case p1 of
        Just x3 ->
            if ((4 + 83) < 81) then
                (({ a = 78, b = "s93" }).b ++ x3)

            else
                ((String.fromInt 73) ++ ("s20" ++ "s87"))

        Nothing ->
            case Nothing of
                Just x4 ->
                    "s50"

                Nothing ->
                    ((("s12" ++ 1) ++ "s61") ++ ("s27" ++ "s62"))


v5 =
    [ (String.length "s19"), (58 + 15) ]


v7 : List Int -> String
v7 p6 =
    "s48"


v8 =
    45


v11 : String -> String -> String
v11 p9 p10 =
    "s84"


v13 : R -> U
v13 p12 =
    case C of
        A n14 ->
            case (Just (String.fromInt 37)) of
                Just x16 ->
                    (B x16)

                Nothing ->
                    (B ({ p12 | a = 7 }).b)

        B s15 ->
            let
                l17 =
                    Nothing
            in
            case C of
                A n18 ->
                    (A (17 + 6))

                B s19 ->
                    C

                C ->
                    (B (v7 v5))

        C ->
            C
