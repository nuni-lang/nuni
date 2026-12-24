-- expect: reject patterns
-- expect-region: 92:17-92:22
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
    ({ a = 36, b = "s22" }).a


v4 p2 p3 =
    case (A v1) of
        A n5 ->
            case (Just "s19") of
                Just x7 ->
                    (A (79 + v1))

                Nothing ->
                    (A 20)

        B s6 ->
            let
                l8 =
                    [ ({ a = 31, b = "s95" }).a, ({ a = 73, b = "s89" }).a ]
            in
            case C of
                A n9 ->
                    (B (String.fromInt v1))

                B s10 ->
                    (A v1)

                C ->
                    (B s6)

        C ->
            case (B (p2 ++ p2)) of
                A n11 ->
                    (A n11)

                B s12 ->
                    C

                C ->
                    (A v1)


v13 : String
v13 =
    if ((54 + 92) < 22) then
        let
            l14 =
                []
        in
        case (Just "s17") of
            Just x15 ->
                ({ a = 70, b = "s65" }).b

            Nothing ->
                (({ a = 73, b = "s72" }).b ++ "s84")

    else
        if False then
            case Nothing of
                Just x16 ->
                    x16

                Nothing ->
                    (("s3" ++ "s2") ++ "s51")

        else
            let
                l17 =
                    { a = (String.length "s62"), b = ("s37" ++ "s7") }
            in
            case C of
                A n18 ->
                    ({ l17 | a = 73 }).b

                B s19 ->
                    s19

                B s19 ->
                    ({ a = 9, b = "s24" }).b

                C ->
                    ({ a = 9, b = "s24" }).b
