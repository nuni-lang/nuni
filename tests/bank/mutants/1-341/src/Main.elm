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


v3 : Int -> List Int -> Int
v3 p1 p2 =
    p1


v6 : String -> Maybe String -> R
v6 p4 p5 =
    { a = ({ a = 86, b = "s93" }).a, b = "s14" }


v7 =
    case (Just ("s26" ++ "s91")) of
        Just x8 ->
            ((List.length []) == (List.length []))

        Nothing ->
            (not (44 == 87))


v10 : List Int -> String
v10 p9 =
    if v7 then
        ({ a = 13, b = "s30" }).b

    else
        if v7 then
            if v7 then
                "s6"

            else
                (({ a = 88, b = "s78" }).b ++ (String.fromInt 55))

        else
            "s49"


v11 : R
v11 =
    if v7 then
        { a = (v3 87 []), b = (v10 []) }

    else
        { a = (v3 98 []), b = ({ a = 19, b = "s27" }).b }


v12 =
    case (A 52) of
        A n13 ->
            case (A ({ a = n13, b = "s82" }).a) of
                A n15 ->
                    (v3 n15 (List.map (> \e17 -> n15) []))

                B s16 ->
                    (v3 ({ a = n13, b = "s27" }).a (37 :: []))

                C ->
                    n13

        B s14 ->
            ({ a = 54, b = s14 }).a

        C ->
            96
