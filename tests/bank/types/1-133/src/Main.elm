-- expect: reject types
-- expect-region: 25:34-25:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Maybe String
v2 p1 =
    case (B ({ a = 71, b = p1 }).b) of
        A n3 ->
            case C of
                A n5 ->
                    (Just ({ a = n3, b = p1 }).b)

                B s6 ->
                    (Just (s6 ++ 1))

                C ->
                    Nothing

        B s4 ->
            case C of
                A n7 ->
                    (Just "s70")

                B s8 ->
                    Nothing

                C ->
                    (Just (p1 ++ "s94"))

        C ->
            Nothing


v9 : String
v9 =
    (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v10 : Int
v10 =
    let
        l11 =
            (B v9)
    in
    case (B "s35") of
        A n12 ->
            case (B (String.fromInt 70)) of
                A n14 ->
                    (String.length (String.fromInt n12))

                B s15 ->
                    n12

                C ->
                    48

        B s13 ->
            (({ a = 63, b = s13 }).a + 47)

        C ->
            ((List.length []) + 21)


v16 : List Int
v16 =
    []


v19 p17 p18 =
    let
        l20 =
            case (B (String.fromInt 61)) of
                A n21 ->
                    True

                B s22 ->
                    (v10 == (36 + v10))

                C ->
                    False
    in
    False


v23 : Maybe String
v23 =
    (Just v9)


v26 p24 p25 =
    let
        l27 =
            (List.length v16)
    in
    { a = ({ a = v10, b = "s48" }).a, b = ({ a = 64, b = v9 }).b }
