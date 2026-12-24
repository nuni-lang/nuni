-- expect: reject names
-- expect-region: 18:5-18:7
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> R -> Bool
v3 p1 p2 =
    p5 p1


v6 : R -> List Int -> String
v6 p4 p5 =
    "s15"


v7 : Maybe String
v7 =
    case (Just "s14") of
        Just x8 ->
            let
                l9 =
                    ((String.length x8) == (String.length "s86"))
            in
            case (Just x8) of
                Just x10 ->
                    (Just "s47")

                Nothing ->
                    (Just "s31")

        Nothing ->
            Nothing


v12 p11 =
    (List.map (\e13 -> e13) (12 :: []))
