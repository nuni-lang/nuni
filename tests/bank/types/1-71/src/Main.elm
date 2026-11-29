-- expect: reject types
-- expect-region: 29:31-29:34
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
    case (B "s80") of
        A n4 ->
            ({ a = 33, b = "s83" }).b

        B s5 ->
            (String.fromInt p1)

        C ->
            if p2 then
                "s96"

            else
                (({ a = (83 + "x"), b = "s59" }).b ++ "s56")


v6 : R
v6 =
    { a = (List.length []), b = (v3 2 False) }


v7 =
    (B (v3 99 False))


v9 : String -> Maybe String
v9 p8 =
    case (B (v3 81 False)) of
        A n10 ->
            case (A n10) of
                A n12 ->
                    Nothing

                B s13 ->
                    Nothing

                C ->
                    (Just p8)

        B s11 ->
            case C of
                A n14 ->
                    Nothing

                B s15 ->
                    (Just s15)

                C ->
                    (Just p8)

        C ->
            if (not (not False)) then
                Nothing

            else
                (Just (v3 31 False))


v17 : U -> String
v17 p16 =
    case Nothing of
        Just x18 ->
            ({ v6 | a = 50 }).b

        Nothing ->
            case (B "s24") of
                A n19 ->
                    "s37"

                B s20 ->
                    ({ a = 70, b = "s19" }).b

                C ->
                    (v6).b


v21 =
    (v9 ({ a = 6, b = "s81" }).b)


v24 : R -> Maybe String -> Int
v24 p22 p23 =
    (String.length ("s80" ++ "s97"))
