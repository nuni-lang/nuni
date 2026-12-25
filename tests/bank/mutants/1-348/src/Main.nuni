-- expect: reject names
-- expect-region: 85:1-85:4
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    case (B ("s38" ++ "s87")) of
        A n2 ->
            C

        B s3 ->
            (B s3)

        C ->
            C


v5 : List Int -> List Int
v5 p4 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l6 =
                    "s31"
            in
            (List.map (\e7 -> e7) (14 :: p4))

        else
            []

    else
        (List.map (\e8 -> e8) [ 48, 66 ])


v10 p9 =
    case (A (String.length "s16")) of
        A n11 ->
            let
                l13 =
                    (v5 (n11 :: []))
            in
            { a = (String.length "s20"), b = "s64" }

        B s12 ->
            { a = (String.length "s49"), b = ({ a = 75, b = s12 }).b }

        C ->
            case Nothing of
                Just x14 ->
                    { a = 23, b = "s73" }

                Nothing ->
                    { a = ({ a = 94, b = "s56" }).a, b = "s99" }


v17 p15 p16 =
    []


v20 : U -> R -> Maybe String
v20 p18 p19 =
    if (not False) then
        let
            l21 =
                (v10 True)
        in
        (Just ({ p19 | a = 61 }).b)

    else
        Nothing


v20 : U -> R -> Maybe String
v20 p18 p19 =
    if (not False) then
        let
            l21 =
                (v10 True)
        in
        (Just ({ p19 | a = 61 }).b)

    else
        Nothing


v22 =
    let
        l23 =
            if ((0 == 67) && True) then
                v1

            else
                v1
    in
    let
        l24 =
            ((String.length "s13") < 44)
    in
    (v17 (v20 C { a = 77, b = "s56" }) (not True))


v26 p25 =
    ((List.length []) == (60 + 95))
