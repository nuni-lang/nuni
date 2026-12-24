-- expect: reject types
-- expect-region: 17:12-17:15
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
    ((64 + "x") < 83)


v4 : U
v4 =
    (A 38)


v5 : Bool
v5 =
    ((String.length "s7") == (41 + 4))


v7 : String -> U
v7 p6 =
    C


v10 : U -> Bool -> Bool
v10 p8 p9 =
    if False then
        p9

    else
        (v3 C (Just "s41"))


v12 p11 =
    case (Just "s6") of
        Just x13 ->
            if (v10 v4 p11) then
                [ (String.length "s13"), (String.length "s87") ]

            else
                [ (61 + 27), 1 ]

        Nothing ->
            []


v15 : List Int -> List Int
v15 p14 =
    if (v3 v4 (Just "s78")) then
        case (v7 ({ a = 91, b = "s88" }).b) of
            A n16 ->
                p14

            B s17 ->
                (84 :: p14)

            C ->
                []

    else
        (v12 (v3 C Nothing))
