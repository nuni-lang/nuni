-- expect: reject types
-- expect-region: 25:39-25:42
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    if (not False) then
        []

    else
        let
            l3 =
                []
        in
        ((List.map (\e4 -> e4) []) ++ "x")


v7 : Bool -> R -> Bool
v7 p5 p6 =
    p5


v10 : R -> List Int -> String
v10 p8 p9 =
    "s15"


v11 : Maybe String
v11 =
    case (Just "s14") of
        Just x12 ->
            let
                l13 =
                    ((String.length x12) == (String.length "s86"))
            in
            case (Just x12) of
                Just x14 ->
                    (Just "s47")

                Nothing ->
                    (Just "s31")

        Nothing ->
            Nothing


v16 p15 =
    (List.map (\e17 -> 56) (v2 { a = 18, b = "s44" }))


v18 : U
v18 =
    if ((45 + 83) == (56 + 15)) then
        (B (String.fromInt 94))

    else
        C


v19 : Bool
v19 =
    ((List.length []) < 32)
