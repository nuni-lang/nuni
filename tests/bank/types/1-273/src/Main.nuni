-- expect: reject types
-- expect-region: 46:31-46:32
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
    { a = 41, b = "s59" }


v2 =
    C


v3 : Bool
v3 =
    (not (not False))


v5 : R -> Bool
v5 p4 =
    v3


v7 : R -> Int
v7 p6 =
    59


v9 p8 =
    let
        l10 =
            let
                l11 =
                    [ (List.length []), (List.length []) ]
            in
            if ((not True) && 1) then
                70

            else
                37
    in
    if True then
        case (A l10) of
            A n12 ->
                (Just ({ p8 | a = 55 }).b)

            B s13 ->
                (Just s13)

            C ->
                (Just "s55")

    else
        case Nothing of
            Just x14 ->
                Nothing

            Nothing ->
                Nothing


v16 p15 =
    case (v9 { a = 42, b = "s87" }) of
        Just x17 ->
            []

        Nothing ->
            (List.map (\e18 -> (v7 { v1 | a = 92 })) [ 53, 24 ])
