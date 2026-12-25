-- expect: reject syntax
-- expect-region: 41:7-41:9
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> U -> List Int
v3 p1 p2 =
    let
        l4 =
            ((3 + 33) :: [])
    in
    if (98 < (List.length [])) then
        (51 :: l4)

    else
        case p2 of
            A n5 ->
                []

            B s6 ->
                l4

            C ->
                l4


v9 p7 p8 =
    []


v12 : of U -> R -> Maybe String
v12 p10 p11 =
    if (not False) then
        let
            l13 =
                { p11 | a = 52 }
        in
        (Just ({ p11 | a = 61 }).b)

    else
        Nothing
