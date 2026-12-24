-- expect: reject patterns
-- expect-region: 20:13-22:40
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> R -> String
v3 p1 p2 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just ("s83" ++ "s10")) of
                Nothing ->
                    (String.fromInt 38)

        else
            "s8"

    else
        ({ a = 7, b = "s21" }).b


v7 p5 p6 =
    if (True && (63 < 66)) then
        if (({ a = 65, b = "s7" }).a == 3) then
            (not True)

        else
            (not (not False))

    else
        (not (6 == 64))


v9 p8 =
    C
