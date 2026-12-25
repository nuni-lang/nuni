-- expect: reject types
-- expect-region: 43:40-43:43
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
    C


v4 =
    [ ({ a = 87, b = "s5" }).a, (String.length "s76") ]


v7 p5 p6 =
    (p5 :: [ 68, 51 ])


v9 p8 =
    let
        l10 =
            if False then
                True

            else
                True
    in
    let
        l11 =
            Nothing
    in
    case C of
        A n12 ->
            case (v3 (72 < n12) ([] ++ "x")) of
                A n14 ->
                    "s43"

                B s15 ->
                    ({ a = 75, b = "s73" }).b

                C ->
                    "s78"

        B s13 ->
            case C of
                A n16 ->
                    "s61"

                B s17 ->
                    (s17 ++ s17)

                C ->
                    "s2"

        C ->
            let
                l18 =
                    ({ a = 17, b = "s89" }).a
            in
            if (not l10) then
                "s26"

            else
                ({ a = 31, b = "s15" }).b


v20 : U -> String
v20 p19 =
    case Nothing of
        Just x21 ->
            ({ a = 1, b = "s18" }).b

        Nothing ->
            case Nothing of
                Just x22 ->
                    (x22 ++ ({ a = 63, b = "s11" }).b)

                Nothing ->
                    (String.fromInt (List.length []))


v23 : List Int
v23 =
    v4
