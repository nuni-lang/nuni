-- expect: reject types
-- expect-region: 32:12-32:15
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
    C


v3 : List Int -> U
v3 p2 =
    (A ({ a = 3, b = "s65" }).a)


v6 p4 p5 =
    { a = (String.length "s89"), b = p5 }


v9 : String -> U -> U
v9 p7 p8 =
    if (not False) then
        (A "x")

    else
        if (53 == 19) then
            let
                l10 =
                    (v6 (71 + 30) p7)
            in
            C

        else
            v1


v11 : String
v11 =
    if ((String.length "s56") < (List.length [])) then
        if ((List.length []) < 24) then
            case (Just ("s17" ++ "s73")) of
                Just x12 ->
                    ((v6 65 "s76")).b

                Nothing ->
                    ({ a = 72, b = "s16" }).b

        else
            if False then
                ({ a = 97, b = "s79" }).b

            else
                ({ a = 64, b = "s34" }).b

    else
        "s15"
