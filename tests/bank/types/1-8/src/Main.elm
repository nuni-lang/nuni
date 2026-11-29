-- expect: reject types
-- expect-region: 26:16-26:17
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    let
        l3 =
            { a = (85 + 76), b = "s59" }
    in
    ({ l3 | a = 56 }).a


v6 : Bool -> Maybe String -> String
v6 p4 p5 =
    (("s55" ++ 1) ++ (String.fromInt 72))


v9 : U -> List Int -> R
v9 p7 p8 =
    { a = 91, b = (v6 True Nothing) }
