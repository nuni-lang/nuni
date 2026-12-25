-- expect: reject syntax
module Main exposing (..)


type U
    = - A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (Just ("s19" ++ "s24"))


v2 : R
v2 =
    case (A (List.length [])) of
        A n3 ->
            case (B ({ a = 29, b = "s9" }).b) of
                A n5 ->
                    { a = ({ a = n3, b = "s8" }).a, b = "s30" }

                B s6 ->
                    { a = n3, b = s6 }

                C ->
                    { a = (77 + 21), b = ({ a = 26, b = "s5" }).b }

        B s4 ->
            if (True && (63 < 66)) then
                { a = (2 + 67), b = (s4 ++ "s54") }

            else
                { a = (List.length []), b = ({ a = 70, b = "s6" }).b }

        C ->
            case C of
                A n7 ->
                    { a = n7, b = (String.fromInt n7) }

                B s8 ->
                    { a = 18, b = s8 }

                C ->
                    { a = 72, b = (String.fromInt 13) }


v9 : R
v9 =
    v2


v11 : U -> Maybe String
v11 p10 =
    v1


v12 : String
v12 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l13 =
                    "s31"
            in
            (v9).b

        else
            (String.fromInt (v2).a)

    else
        if ((List.length []) == (String.length "s86")) then
            if (48 == (String.length "s2")) then
                ("s82" ++ ("s3" ++ "s17"))

            else
                ({ a = 39, b = "s90" }).b

        else
            let
                l14 =
                    []
            in
            ({ a = 20, b = "s80" }).b


v15 : R
v15 =
    { a = ({ a = 50, b = v12 }).a, b = "s81" }


v16 : R
v16 =
    case (B "s56") of
        A n17 ->
            { v15 | a = n17 }

        B s18 ->
            let
                l19 =
                    (v11 C)
            in
            v9

        C ->
            let
                l20 =
                    { v15 | a = 52 }
            in
            { a = (2 + 61), b = v12 }
