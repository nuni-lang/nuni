-- expect: reject types
-- expect-region: 30:35-30:38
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
    case (Just ("s58" ++ "s50")) of
        Just x4 ->
            ((String.length "s25") == (String.length "s92"))

        Nothing ->
            if True then
                False

            else
                True


v6 p5 =
    ((List.map (\e7 -> 96) []) ++ "x")


v9 : U -> R
v9 p8 =
    { a = (String.length "s73"), b = ("s84" ++ "s32") }


v11 p10 =
    Nothing
