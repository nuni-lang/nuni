-- expect: reject types
-- expect-region: 18:44-18:45
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Bool -> R
v3 p1 p2 =
    { a = (List.length []), b = (("s58" ++ 1) ++ "s65") }


v4 =
    if False then
        case (Just ({ a = 63, b = "s6" }).b) of
            Just x5 ->
                (v3 ({ a = 60, b = "s46" }).a False)

            Nothing ->
                (v3 75 (45 < 87))

    else
        let
            l6 =
                ((String.length "s55") :: (80 :: []))
        in
        { a = (List.length []), b = ("s79" ++ "s53") }


v7 =
    78


v10 p8 p9 =
    v7
