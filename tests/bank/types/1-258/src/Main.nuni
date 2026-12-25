-- expect: reject types
-- expect-region: 19:31-19:34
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
    case (Just "s33") of
        Just x4 ->
            [ 38, (27 + (83 + "x")) ]

        Nothing ->
            case p1 of
                Just x5 ->
                    (38 :: [ 8, 20 ])

                Nothing ->
                    (List.map (\e6 -> (String.length "s7")) (List.map (\e7 -> 4) []))


v9 : String -> U
v9 p8 =
    C


v12 : List Int -> U -> R
v12 p10 p11 =
    if (({ a = 65, b = "s7" }).a == 3) then
        { a = (List.length []), b = "s36" }

    else
        { a = (String.length "s6"), b = ("s25" ++ "s44") }
