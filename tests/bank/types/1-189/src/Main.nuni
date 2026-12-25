-- expect: reject types
-- expect-region: 39:37-39:38
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> R
v2 p1 =
    { a = (10 + p1), b = "s17" }


v5 p3 p4 =
    case (A (String.length "s63")) of
        A n6 ->
            if (not (not False)) then
                Nothing

            else
                p3

        B s7 ->
            p3

        C ->
            case (Just ({ a = 6, b = "s81" }).b) of
                Just x8 ->
                    Nothing

                Nothing ->
                    (Just ("s60" ++ 1))


v11 p9 p10 =
    (87 < (String.length "s87"))


v14 : Bool -> R -> Int
v14 p12 p13 =
    (String.length (String.fromInt 61))


v17 p15 p16 =
    if ((v14 True { a = 85, b = "s24" }) == 99) then
        { a = 42, b = "s27" }

    else
        (v2 36)


v20 : List Int -> R -> String
v20 p18 p19 =
    (p19).b
