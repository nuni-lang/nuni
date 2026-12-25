-- expect: reject types
-- expect-region: 26:30-26:31
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Int -> Bool
v3 p1 p2 =
    True


v6 p4 p5 =
    if ((String.length "s78") == 3) then
        []

    else
        case (Just ("s27" ++ 1)) of
            Just x7 ->
                (List.map (\e8 -> ({ a = 70, b = "s65" }).a) [ 24, 82 ])

            Nothing ->
                (List.map (\e9 -> e9) [])


v11 p10 =
    Nothing
