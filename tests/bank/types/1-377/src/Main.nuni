-- expect: reject types
-- expect-region: 33:38-33:39
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Int -> Bool
v3 p1 p2 =
    ((44 < 37) && (92 < 18))


v5 : Maybe String -> String
v5 p4 =
    case p4 of
        Just x6 ->
            if (v3 { a = 4, b = x6 } 6) then
                x6

            else
                ((x6 ++ "s61") ++ "s40")

        Nothing ->
            if False then
                (("s47" ++ ("s87" ++ 1)) ++ ("s53" ++ "s6"))

            else
                ({ a = 75, b = "s35" }).b


v9 p7 p8 =
    let
        l10 =
            5
    in
    { a = 77, b = (String.fromInt 15) }
