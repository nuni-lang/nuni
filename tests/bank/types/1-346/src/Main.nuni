-- expect: reject types
-- expect-region: 30:25-30:26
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
    (List.length [])


v6 : String -> List Int -> Maybe String
v6 p4 p5 =
    (Just p4)


v7 =
    let
        l8 =
            (List.map (\e9 -> e9) [ 45, 28 ])
    in
    case (Just ("s3" ++ 1)) of
        Just x10 ->
            (A (82 + 89))

        Nothing ->
            let
                l11 =
                    { a = ({ a = 84, b = "s4" }).a, b = "s13" }
            in
            (A (List.length []))
