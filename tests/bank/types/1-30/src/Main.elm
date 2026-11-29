-- expect: reject types
-- expect-region: 26:41-26:42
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
    (({ a = 21, b = "s72" }).b ++ "s18")


v6 : Int -> Bool -> U
v6 p4 p5 =
    if ((not p5) && (not False)) then
        let
            l7 =
                { a = p4, b = ("s95" ++ 1) }
        in
        (B (l7).b)

    else
        (B (String.fromInt p4))


v8 : Bool
v8 =
    let
        l9 =
            if (53 == 19) then
                (String.fromInt 59)

            else
                (v3 (not True) Nothing)
    in
    False


v11 : Int -> R
v11 p10 =
    { a = ({ a = p10, b = "s25" }).a, b = ({ a = 92, b = "s37" }).b }
