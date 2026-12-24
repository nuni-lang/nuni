-- expect: reject types
-- expect-region: 43:30-43:33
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
    p2


v6 p4 p5 =
    False


v7 =
    (("s4" ++ "s70") ++ "s72")


v9 : String -> Int
v9 p8 =
    if (v6 [] v7) then
        (List.length (List.map (\e10 -> 18) []))

    else
        let
            l11 =
                C
        in
        case Nothing of
            Just x12 ->
                28

            Nothing ->
                ((14 + 36) + "x")


v14 : List Int -> Int
v14 p13 =
    case (B "s35") of
        A n15 ->
            case (B (String.fromInt 70)) of
                A n17 ->
                    (List.length [ 65, n17 ])

                B s18 ->
                    48

                C ->
                    ({ a = 6, b = "s58" }).a

        B s16 ->
            ((String.length "s21") + 80)

        C ->
            87


v20 p19 =
    let
        l21 =
            case (B (String.fromInt 61)) of
                A n22 ->
                    True

                B s23 ->
                    (79 < (41 + 36))

                C ->
                    True
    in
    { a = (v9 v7), b = "s42" }


v24 : U
v24 =
    (A 35)
