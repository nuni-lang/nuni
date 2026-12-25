-- expect: reject types
-- expect-region: 23:60-23:61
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
    case (Just (String.fromInt 98)) of
        Just x2 ->
            { a = (List.length []), b = x2 }

        Nothing ->
            if (53 == 19) then
                { a = (String.length "s19"), b = ("s59" ++ 1) }

            else
                { a = 71, b = ({ a = 30, b = "s98" }).b }


v3 =
    v1


v4 : String
v4 =
    if ((String.length "s56") < (List.length [])) then
        if ((List.length []) < 24) then
            case (Just ("s17" ++ "s73")) of
                Just x5 ->
                    (v3).b

                Nothing ->
                    ({ v3 | a = 73 }).b

        else
            "s84"

    else
        if False then
            case Nothing of
                Just x6 ->
                    x6

                Nothing ->
                    (("s3" ++ "s2") ++ "s51")

        else
            let
                l7 =
                    { a = (List.length []), b = ("s37" ++ "s7") }
            in
            case C of
                A n8 ->
                    ({ l7 | a = 73 }).b

                B s9 ->
                    s9

                C ->
                    ({ a = 95, b = "s9" }).b


v12 p10 p11 =
    if (p11 == (String.length "s31")) then
        let
            l13 =
                { a = (List.length []), b = "s84" }
        in
        let
            l14 =
                (Just v4)
        in
        l14

    else
        let
            l15 =
                { v3 | a = p11 }
        in
        (Just v4)


v16 : R
v16 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just v4) of
                Just x17 ->
                    v1

                Nothing ->
                    { v1 | a = (List.length []) }

        else
            { a = ({ a = 21, b = "s41" }).a, b = (String.fromInt 40) }

    else
        case (v12 (B v4) 36) of
            Just x18 ->
                { a = (v3).a, b = "s54" }

            Nothing ->
                { v1 | a = (String.length "s5") }


v20 p19 =
    True
