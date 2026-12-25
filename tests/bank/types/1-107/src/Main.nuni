-- expect: reject types
-- expect-region: 52:26-52:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    True


v3 : Int -> List Int
v3 p2 =
    []


v4 =
    True


v7 : Bool -> U -> Maybe String
v7 p5 p6 =
    let
        l8 =
            let
                l9 =
                    { a = (String.length "s54"), b = ({ a = 31, b = "s73" }).b }
            in
            let
                l10 =
                    57
            in
            case (A l10) of
                A n11 ->
                    l10

                B s12 ->
                    l10

                C ->
                    l10
    in
    case (Just ("s70" ++ 1)) of
        Just x13 ->
            (Just (x13 ++ "s94"))

        Nothing ->
            Nothing


v14 : String
v14 =
    (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v15 : Int
v15 =
    let
        l16 =
            (B v14)
    in
    case (B "s35") of
        A n17 ->
            case (B (String.fromInt 70)) of
                A n19 ->
                    (String.length (String.fromInt n17))

                B s20 ->
                    n17

                C ->
                    48

        B s18 ->
            (({ a = 63, b = s18 }).a + 47)

        C ->
            ((List.length []) + 21)
