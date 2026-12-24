-- expect: reject types
-- expect-region: 33:49-33:52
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
    Nothing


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
                    (Just (String.fromInt (86 + "x")))

                B s12 ->
                    Nothing

                C ->
                    (Just ({ a = 83, b = "s9" }).b)

        C ->
            (v2 { a = 60, b = "s52" })


v13 =
    case (B ({ a = 3, b = "s29" }).b) of
        A n14 ->
            case (B (String.fromInt n14)) of
                A n16 ->
                    (A n14)

                B s17 ->
                    (A (String.length "s71"))

                C ->
                    (A n14)

        B s15 ->
            case C of
                A n18 ->
                    (A (v5 n18 True))

                B s19 ->
                    (B ({ a = 66, b = "s29" }).b)

                C ->
                    C

        C ->
            (A 9)


v21 p20 =
    let
        l22 =
            if True then
                v13

            else
                v13
    in
    (Just (String.fromInt 77))
