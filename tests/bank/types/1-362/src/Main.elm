-- expect: reject types
-- expect-region: 22:39-22:40
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    C


v3 : List Int -> List Int
v3 p2 =
    if (18 < (String.length ("s45" ++ 1))) then
        if False then
            let
                l4 =
                    "s31"
            in
            (List.map (\e5 -> e5) (14 :: p2))

        else
            []

    else
        (List.map (\e6 -> e6) [ 48, 66 ])


v8 p7 =
    case (A (String.length "s16")) of
        A n9 ->
            let
                l11 =
                    (v3 (n9 :: []))
            in
            { a = (String.length "s20"), b = "s64" }

        B s10 ->
            { a = (String.length "s49"), b = ({ a = 75, b = s10 }).b }

        C ->
            case Nothing of
                Just x12 ->
                    { a = 23, b = "s73" }

                Nothing ->
                    { a = ({ a = 94, b = "s56" }).a, b = "s99" }


v15 p13 p14 =
    []
