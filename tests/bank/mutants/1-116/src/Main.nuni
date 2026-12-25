-- expect: reject types
-- expect-region: 81:21-81:28
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Int -> Int
v3 p1 p2 =
    if ((54 + 92) < 22) then
        let
            l4 =
                []
        in
        case (Just "s73") of
            Just x5 ->
                ({ a = p2, b = "s14" }).a

            Nothing ->
                82

    else
        (p2 + ({ a = p2, b = "s13" }).a)


v7 p6 =
    51


v10 p8 p9 =
    case C of
        A n11 ->
            Nothing

        B s12 ->
            case (B "s92") of
                A n13 ->
                    (Just ({ a = 73, b = s12 }).b)

                B s14 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v16 p15 =
    (String.fromInt 87)


v18 p17 =
    case C of
        A n19 ->
            case (A 84) of
                A n21 ->
                    (v10 [ 16, 37 ] (String.fromInt n19))

                B s22 ->
                    Nothing

                C ->
                    Nothing

        B s20 ->
            case C of
                A n23 ->
                    (Just)

                B s24 ->
                    Nothing

                C ->
                    (Just ("s29" ++ s20))

        C ->
            (v10 (64 :: []) "s83")


v25 : U
v25 =
    (A 38)
