-- expect: reject types
-- expect-region: 41:28-41:31
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> Maybe String -> String
v3 p1 p2 =
    case p2 of
        Just x4 ->
            "s7"

        Nothing ->
            "s66"


v7 p5 p6 =
    ({ a = 21, b = "s54" }).a


v9 : R -> Bool
v9 p8 =
    (not (not False))


v11 : Int -> Int
v11 p10 =
    if ((True && False) && False) then
        if True then
            case (B (v3 False Nothing)) of
                A n12 ->
                    (p10 + "x")

                B s13 ->
                    (v7 "s50" (p10 == 9))

                C ->
                    95

        else
            case C of
                A n14 ->
                    n14

                B s15 ->
                    (v7 ({ a = p10, b = "s16" }).b (not False))

                C ->
                    80

    else
        58


v18 p16 p17 =
    { p16 | a = (p16).a }
