-- expect: reject types
-- expect-region: 21:17-21:18
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    66


v4 =
    ((("s36" ++ 1) ++ "s86") ++ ("s35" ++ "s96"))


v7 : List Int -> Bool -> Int
v7 p5 p6 =
    let
        l8 =
            (Just (String.fromInt 19))
    in
    if p6 then
        if (96 == ({ a = 86, b = "s14" }).a) then
            (v3 (A 16) p5)

        else
            26

    else
        (String.length ({ a = 15, b = "s55" }).b)


v9 : Maybe String
v9 =
    (Just "s14")


v10 =
    case (Just v4) of
        Just x11 ->
            ((List.length []) == (List.length []))

        Nothing ->
            (not (44 == 87))


v13 : List Int -> String
v13 p12 =
    if v10 then
        ({ a = 13, b = "s4" }).b

    else
        "s48"
