-- expect: reject types
-- expect-region: 18:48-18:49
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> List Int
v2 p1 =
    (List.map (\e3 -> ({ a = 48, b = ("s41" ++ 1) }).a) (40 :: []))


v4 : List Int
v4 =
    let
        l5 =
            (v2 [])
    in
    case (Just (String.fromInt 35)) of
        Just x6 ->
            []

        Nothing ->
            []


v9 : U -> Bool -> R
v9 p7 p8 =
    case (A (6 + 64)) of
        A n10 ->
            case p7 of
                A n12 ->
                    { a = 17, b = "s39" }

                B s13 ->
                    { a = 61, b = ({ a = n10, b = "s46" }).b }

                C ->
                    { a = (String.length "s27"), b = "s1" }

        B s11 ->
            { a = ({ a = 80, b = s11 }).a, b = ("s95" ++ s11) }

        C ->
            if False then
                { a = 31, b = ({ a = 91, b = "s88" }).b }

            else
                { a = 27, b = (String.fromInt 7) }


v14 : String
v14 =
    "s13"
