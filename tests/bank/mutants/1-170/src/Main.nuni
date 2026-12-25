-- expect: reject types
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
    let
        l2 =
            case (Just (String.fromInt 13)) of
                Just x3 ->
                    Nothing

                Nothing ->
                    (Just "s37")
    in
    [ (30 + 10), (1 + 73) ]


v4 : U
v4 =
    if (({ a = 95, b = "s9" }).a < (String.length "s43")) then
        case C of
            A n5 ->
                (B ({ a = n5, b = "s49" }).b)

            B s6 ->
                (B (String.fromInt 29))

            C ->
                (B "s37")

    else
        C


v9 : List Int -> U -> List Int
v9 p7 p8 =
    if (not (95 == 37)) then
        let
            l10 =
                v1
        in
        []

    else
        (List.map (\e11 -> e11) v1)


v14 p12 p13 =
    case (Just "s33") of
        Just x15 ->
            v1

        Nothing ->
            case (Just "s83") of
                Just x16 ->
                    v1

                Nothing ->
                    [ (34 + 8), ({ a = 49, b = "s8" }).a ]


v18 p17 =
    if ((String.length p17) == ({ a = 18, b = "s53" }).a) then
        v1

    else
        (3 :: [])


v19 : R
v19 =
    { a = (String.length String.length "s70"), b = ({ a = 73, b = "s34" }).b }


v20 : Int
v20 =
    if (not False) then
        18

    else
        case C of
            A n21 ->
                n21

            B s22 ->
                (String.length ("s87" ++ "s25"))

            C ->
                ((v19).a + (List.length []))
