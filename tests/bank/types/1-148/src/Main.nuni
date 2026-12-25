-- expect: reject types
-- expect-region: 28:34-28:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    { a = (16 + 84), b = "s35" }


v4 p2 p3 =
    p2


v6 p5 =
    let
        l7 =
            case (Just ("s27" ++ 1)) of
                Just x8 ->
                    (Just x8)

                Nothing ->
                    Nothing
    in
    case (B "s90") of
        A n9 ->
            if ((String.length "s86") == 16) then
                (List.map (\e11 -> (v1).a) [ 61, 65 ])

            else
                (List.map (\e12 -> 49) [ 31, 29 ])

        B s10 ->
            case (B (v4 "s84" "s74")) of
                A n13 ->
                    (16 :: [ 71, 38 ])

                B s14 ->
                    [ 69, 53 ]

                C ->
                    (List.map (\e15 -> e15) [])

        C ->
            []
