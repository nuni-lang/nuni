-- expect: reject types
-- expect-region: 22:18-22:19
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    { a = 58, b = ("s32" ++ "s8") }


v2 : U
v2 =
    (B ("s54" ++ 1))


v5 : String -> Maybe String -> Maybe String
v5 p3 p4 =
    let
        l6 =
            case (Just "s73") of
                Just x7 ->
                    (List.map (\e8 -> (List.length [])) (List.map (\e9 -> 76) []))

                Nothing ->
                    (List.map (\e10 -> (e10 + e10)) (List.map (\e11 -> e11) []))
    in
    let
        l12 =
            64
    in
    p4


v13 : Int
v13 =
    (String.length ("s57" ++ "s30"))


v15 : Bool -> R
v15 p14 =
    { v1 | a = (String.length "s86") }


v17 p16 =
    (Just ("s24" ++ "s57"))
