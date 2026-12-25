-- expect: reject types
-- expect-region: 34:17-34:20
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
    if p1 then
        "s18"

    else
        let
            l4 =
                (Just "s57")
        in
        case Nothing of
            Just x5 ->
                "s72"

            Nothing ->
                ({ a = 72, b = "s32" }).b


v7 p6 =
    { a = (41 + "x"), b = ({ a = 31, b = "s73" }).b }


v8 =
    case C of
        A n9 ->
            ({ a = 63, b = "s97" }).a

        B s10 ->
            51

        C ->
            (List.length [ 4, 70 ])


v13 p11 p12 =
    if (not True) then
        v8

    else
        v8


v16 : String -> Maybe String -> Maybe String
v16 p14 p15 =
    p15


v18 : U -> Maybe String
v18 p17 =
    if (not True) then
        case (B "s24") of
            A n19 ->
                Nothing

            B s20 ->
                (Just ({ a = 11, b = "s94" }).b)

            C ->
                (Just (String.fromInt v8))

    else
        Nothing
