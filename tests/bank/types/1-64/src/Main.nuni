-- expect: reject types
-- expect-region: 21:52-21:53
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
    let
        l4 =
            let
                l5 =
                    (p2 < (String.length ("s53" ++ 1)))
            in
            []
    in
    if p1 then
        let
            l6 =
                (String.fromInt p2)
        in
        case (B (l6 ++ l6)) of
            A n7 ->
                { a = p2, b = l6 }

            B s8 ->
                { a = p2, b = l6 }

            C ->
                { a = p2, b = (String.fromInt 92) }

    else
        if True then
            let
                l9 =
                    []
            in
            let
                l10 =
                    ((p2 + 14) + 82)
            in
            { a = p2, b = "s35" }

        else
            { a = p2, b = ({ a = p2, b = "s34" }).b }


v11 =
    let
        l12 =
            case (Just (String.fromInt 13)) of
                Just x13 ->
                    Nothing

                Nothing ->
                    (Just "s37")
    in
    [ (30 + 10), (1 + 73) ]


v14 : U
v14 =
    if (({ a = 95, b = "s9" }).a < (String.length "s43")) then
        case C of
            A n15 ->
                (B ({ a = n15, b = "s49" }).b)

            B s16 ->
                (B (String.fromInt 29))

            C ->
                (B "s37")

    else
        C


v19 : List Int -> U -> List Int
v19 p17 p18 =
    if (not (95 == 37)) then
        let
            l20 =
                v11
        in
        []

    else
        (List.map (\e21 -> e21) v11)


v24 p22 p23 =
    case (Just "s33") of
        Just x25 ->
            v11

        Nothing ->
            case (Just "s83") of
                Just x26 ->
                    v11

                Nothing ->
                    [ (34 + 8), ({ a = 49, b = "s8" }).a ]


v28 p27 =
    if ((String.length p27) == ({ a = 18, b = "s53" }).a) then
        v11

    else
        (3 :: [])
