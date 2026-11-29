-- expect: reject names
-- expect-region: 24:17-24:21
module Main exposing (..)


type U
    = A Int
    | B String String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> String -> String
v3 p1 p2 =
    case (Just ({ a = 91, b = p2 }).b) of
        Just x4 ->
            case C of
                A n5 ->
                    (p2 ++ (x4 ++ x4))

                B s6 ->
                    ({ a = 87, b = "s30" }).b

                C ->
                    ({ a = 76, b = x4 }).b

        Nothing ->
            case (B p2) of
                A n7 ->
                    "s24"

                B s8 ->
                    ({ a = 13, b = "s4" }).b

                C ->
                    p2


v9 =
    if True then
        False

    else
        (not (55 < 90))


v11 p10 =
    case (Just (v3 True "s8")) of
        Just x12 ->
            (x12 ++ (v3 v9 "s85"))

        Nothing ->
            (v3 False (v3 False "s18"))


v14 p13 =
    "s38"
