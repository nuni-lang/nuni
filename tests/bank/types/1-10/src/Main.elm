-- expect: reject types
-- expect-region: 19:31-19:34
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> R -> List Int
v3 p1 p2 =
    if (76 == 59) then
        ((22 + 93) :: [ (80 + "x"), 53 ])

    else
        case (A 55) of
            A n4 ->
                (n4 :: (List.map (\e6 -> e6) []))

            B s5 ->
                [ (p2).a, (List.length []) ]

            C ->
                []


v9 : Maybe String -> List Int -> List Int
v9 p7 p8 =
    let
        l10 =
            case (B "s5") of
                A n11 ->
                    C

                B s12 ->
                    (B (String.fromInt 53))

                C ->
                    C
    in
    case C of
        A n13 ->
            case (A n13) of
                A n15 ->
                    p8

                B s16 ->
                    (List.map (\e17 -> 53) (n13 :: []))

                C ->
                    []

        B s14 ->
            case p7 of
                Just x18 ->
                    p8

                Nothing ->
                    (v3 l10 { a = 71, b = s14 })

        C ->
            ((String.length "s78") :: p8)


v20 p19 =
    (String.fromInt (p19 + 14))


v23 p21 p22 =
    Nothing


v24 =
    ({ a = 79, b = "s61" }).a
