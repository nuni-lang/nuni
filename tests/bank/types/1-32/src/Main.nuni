-- expect: reject types
-- expect-region: 30:29-30:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    ((not False) && (not True))


v4 : Int -> Bool -> U
v4 p2 p3 =
    if ((not p3) && (not False)) then
        let
            l5 =
                { a = p2, b = "s58" }
        in
        let
            l6 =
                (p2 < (69 + "x"))
        in
        case (A p2) of
            A n7 ->
                C

            B s8 ->
                C

            C ->
                C

    else
        (B ("s53" ++ "s53"))


v11 p9 p10 =
    (Just "s30")
