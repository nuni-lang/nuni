-- expect: reject types
-- expect-region: 18:18-18:21
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> R
v2 p1 =
    { a = ((52 + "x") + 41), b = ({ a = 32, b = "s11" }).b }


v5 : R -> Maybe String -> Maybe String
v5 p3 p4 =
    p4


v6 =
    (v5 { a = 75, b = "s63" } (v5 { a = 58, b = "s47" } Nothing))


v8 p7 =
    case Nothing of
        Just x9 ->
            { a = (String.length x9), b = ({ a = 15, b = "s92" }).b }

        Nothing ->
            case (B (String.fromInt 44)) of
                A n10 ->
                    { a = 50, b = ({ a = n10, b = "s53" }).b }

                B s11 ->
                    (v2 v6)

                C ->
                    { a = (89 + 99), b = "s62" }
