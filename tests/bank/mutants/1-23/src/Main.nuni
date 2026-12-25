-- expect: reject types
-- expect-region: 57:34-57:37
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> List Int -> Int
v3 p1 p2 =
    (String.length (p1).b)


v4 =
    case (Just "s50") of
        Just x5 ->
            ((95 == 28) && False)

        Nothing ->
            if False then
                ((4 == 49) && True)

            else
                ((List.length []) < (v3 { a = 28, b = "s84" } []))


v8 p6 p7 =
    case (B "s80") of
        A n9 ->
            ({ a = 33, b = "s83" }).b

        B s10 ->
            (String.fromInt p6)

        C ->
            if v4 then
                "s96"

            else
                (({ a = 83, b = "s59" }).b ++ "s56")


v11 : R
v11 =
    { a = (List.length []), b = "s57" }


v12 : Bool
v12 =
    ((32 + 99) < (v3 { v11 | a = "0" } []))
