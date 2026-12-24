-- expect: reject patterns
-- expect-region: 58:9-63:51
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    let
        l3 =
            case p1 of
                Just x4 ->
                    { a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = "s28" }
    in
    case (A (List.length [])) of
        A n5 ->
            case (B ({ a = n5, b = "s85" }).b) of
                A n7 ->
                    (B "s10")

                B s8 ->
                    C

                C ->
                    C

        B s6 ->
            (A 38)

        C ->
            C


v10 p9 =
    if ((String.length "s41") < (List.length [])) then
        case C of
            A n11 ->
                (7 :: [ 44, 92 ])

            B s12 ->
                (({ a = 35, b = s12 }).a :: (66 :: []))

            C ->
                [ (List.length []), (List.length []) ]

    else
        case (A (6 + 64)) of
            B s14 ->
                [ 39, ({ a = 72, b = "s5" }).a ]

            C ->
                (List.map (\e15 -> 87) [ 40, 24 ])


v16 : R
v16 =
    { a = 79, b = ("s18" ++ "s0") }
