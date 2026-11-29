-- expect: reject names
-- expect-region: 60:1-60:3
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
    if True then
        let
            l3 =
                ({ a = 83, b = "s59" }).b
        in
        if False then
            (String.length (String.fromInt 94))

        else
            2

    else
        case p1 of
            A n4 ->
                (String.length ("s32" ++ "s99"))

            B s5 ->
                ({ a = 78, b = "s41" }).a

            C ->
                (String.length (String.fromInt 73))


v6 =
    case C of
        A n7 ->
            ({ a = n7, b = "s34" }).a

        B s8 ->
            74

        C ->
            case C of
                A n9 ->
                    n9

                B s10 ->
                    (v2 (B s10))

                C ->
                    (List.length [ 7, 30 ])


v6 =
    case C of
        A n7 ->
            ({ a = n7, b = "s34" }).a

        B s8 ->
            74

        C ->
            case C of
                A n9 ->
                    n9

                B s10 ->
                    (v2 (B s10))

                C ->
                    (List.length [ 7, 30 ])


v12 : U -> U
v12 p11 =
    (A (v2 p11))
