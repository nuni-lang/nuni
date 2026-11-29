-- expect: reject types
-- expect-region: 21:31-21:34
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Bool -> U
v3 p1 p2 =
    if p2 then
        let
            l4 =
                (({ a = (87 + "x"), b = "s15" }).b ++ ("s28" ++ "s42"))
        in
        let
            l5 =
                p2
        in
        (A p1)

    else
        (B ({ a = 81, b = "s95" }).b)


v6 : List Int
v6 =
    case (Just ({ a = 15, b = "s9" }).b) of
        Just x7 ->
            [ (String.length "s75"), ({ a = 33, b = "s63" }).a ]

        Nothing ->
            (45 :: (66 :: []))


v10 p8 p9 =
    (({ p8 | a = 15 }).a + 42)


v12 : Int -> List Int
v12 p11 =
    v6


v14 p13 =
    (p13).b
