-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> String
v2 p1 =
    p1


v3 : List Int
v3 =
    if (68 == (26 + 41)) then
        (List.map (\e4 -> (List.length [])) (55 :: []))

    else
        []


v6 : Bool -> List Int
v6 p5 =
    v3


v9 p7 p8 =
    case (Just "s0") of
        Just x10 ->
            (Just ("s47" ++ "s21"))

        Nothing ->
            if then False
                (Just (v2 p7))

            else
                (Just (String.fromInt 13))
