-- expect: reject types
-- expect-region: 41:80-41:83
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
    case Nothing of
        Just x2 ->
            (Just "s97")

        Nothing ->
            (Just (String.fromInt 87))


v5 : Bool -> R -> Int
v5 p3 p4 =
    (String.length (String.fromInt 61))


v8 p6 p7 =
    if (not True) then
        let
            l9 =
                C
        in
        case l9 of
            A n10 ->
                { a = n10, b = "s27" }

            B s11 ->
                { a = (v5 p7 { a = 86, b = "s31" }), b = (String.fromInt (27 + "x")) }

            C ->
                { a = (v5 p7 { a = 36, b = "s75" }), b = (String.fromInt 19) }

    else
        if p7 then
            if (96 == ({ a = 86, b = "s47" }).a) then
                { a = 70, b = "s37" }

            else
                { a = 16, b = ("s68" ++ "s14") }

        else
            { a = 32, b = ({ a = 0, b = "s38" }).b }


v14 p12 p13 =
    let
        l15 =
            [ (p13).a, (String.length "s53") ]
    in
    case p12 of
        Just x16 ->
            if ((True && True) && (True && False)) then
                (A (5 + 76))

            else
                C

        Nothing ->
            C


v18 : Maybe String -> String
v18 p17 =
    case v1 of
        Just x19 ->
            if ((v5 False { a = 36, b = x19 }) < (v5 False { a = 88, b = x19 })) then
                x19

            else
                "s61"

        Nothing ->
            let
                l20 =
                    (B ({ a = 94, b = "s8" }).b)
            in
            (String.fromInt (v5 True { a = 97, b = "s50" }))


v21 =
    (Just (v18 v1))


v23 : Int -> Int
v23 p22 =
    (List.length (23 :: []))
