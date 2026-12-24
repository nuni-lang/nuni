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


v2 p1 =
    case Nothing of
        Just x3 ->
            { a = 80, b = x3 }

        Nothing ->
            case (B ({ a = 92, b = "s73" }).b) of
                A n4 ->
                    { a = (String.length "s44"), b = (String.fromInt n4) }

                B s5 ->
                    { a = (String.length s5), b - = ("s36" ++ s5) }

                C ->
                    { a = (89 + 99), b = "s62" }


v7 p6 =
    p6


v10 p8 p9 =
    let
        l11 =
            (List.length [ 59, 23 ])
    in
    { a = ({ a = 7, b = p8 }).a, b = (String.fromInt l11) }


v13 : String -> String
v13 p12 =
    p12


v14 : List Int
v14 =
    if (68 == (26 + 41)) then
        (List.map (\e15 -> (List.length [])) (55 :: []))

    else
        []
