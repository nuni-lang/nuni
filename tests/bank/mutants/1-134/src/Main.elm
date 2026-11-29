-- expect: reject patterns
-- expect-region: 22:9-22:16
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    case (Just "s17") of
        Just x2 ->
            { a = ({ a = 96, b = x2 }).a, b = ("s82" ++ "s73") }

        Just x2 ->
            { a = (35 + 91), b = ("s97" ++ "s79") }

        Nothing ->
            { a = (35 + 91), b = ("s97" ++ "s79") }


v5 : Int -> Bool -> Int
v5 p3 p4 =
    p3


v8 p6 p7 =
    case C of
        A n9 ->
            Nothing

        B s10 ->
            case (B "s92") of
                A n11 ->
                    (Just ({ a = n11, b = "s16" }).b)

                B s12 ->
                    (Just (String.fromInt 95))

                C ->
                    Nothing

        C ->
            (Just "s61")


v14 p13 =
    (String.fromInt 87)


v16 p15 =
    case C of
        A n17 ->
            case (A 84) of
                A n19 ->
                    (v8 [ 16, 37 ] (String.fromInt n17))

                B s20 ->
                    Nothing

                C ->
                    Nothing

        B s18 ->
            case C of
                A n21 ->
                    (Just (v14 s18))

                B s22 ->
                    Nothing

                C ->
                    (Just ("s29" ++ s18))

        C ->
            (v8 (64 :: []) "s83")
