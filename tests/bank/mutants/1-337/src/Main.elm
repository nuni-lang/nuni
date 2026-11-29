-- expect: reject names
-- expect-region: 27:5-27:7
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    if (68 == (26 + 41)) then
        (List.map (\e2 -> (List.length [])) (55 :: []))

    else
        []


v4 : Bool -> List Int
v4 p3 =
    V1


v7 p5 p6 =
    case (Just "s0") of
        Just x8 ->
            (Just ({ a = 30, b = "s47" }).b)

        Nothing ->
            (Just p5)
