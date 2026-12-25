-- expect: reject syntax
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
    (String.length (String.fromInt 70))


v4 : R -> Maybe String -> Maybe String
v4 p2 p3 =
    (Just ("s84" ++ "s32"))


v6 p5 =
    Nothing


v9 : Int -> Bool -> Int
v9 p7 p8 =
    p7


v12 p10 p11 =
    case C of
        A n13 ->
            Nothing

        B s14 ->
            case (B "s92") of
                A n15 ->
                    (Just (String.fromInt 86))

                B s16 ->
                    Nothing

                C ->
                    (Just ({ a = 95, b = p11 }).b)

        C ->
            case C of
                A n17 ->
                    (v4 { a  83, b = p11 } (Just p11))

                B s18 ->
                    (Just ({ a = v1, b = "s22" }).b)

                C ->
                    Nothing


v19 =
    (Just "s80")


v21 p20 =
    let
        l22 =
            case p20 of
                Just x23 ->
                    { a = 26, b = ("s24" ++ x23) }

                Nothing ->
                    { a = (String.length "s66"), b = ({ a = v1, b = "s22" }).b }
    in
    if False then
        case (v4 l22 (Just "s26")) of
            Just x24 ->
                (A v1)

            Nothing ->
                (B (String.fromInt 7))

    else
        case (B (String.fromInt 40)) of
            A n25 ->
                (B "s18")

            B s26 ->
                (B "s44")

            C ->
                (A (l22).a)
