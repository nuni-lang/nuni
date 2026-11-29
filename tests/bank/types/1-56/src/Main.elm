-- expect: reject types
-- expect-region: 31:47-31:48
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> Maybe String -> Bool
v3 p1 p2 =
    False


v6 p4 p5 =
    let
        l7 =
            let
                l8 =
                    (p5 < (String.length "s98"))
            in
            []
    in
    if p4 then
        { a = (List.length []), b = ("s53" ++ 1) }

    else
        let
            l9 =
                (B "s59")
        in
        { a = (List.length l7), b = ("s75" ++ "s16") }


v10 : Int
v10 =
    32


v13 p11 p12 =
    if (v10 == v10) then
        case (Just ("s17" ++ "s73")) of
            Just x14 ->
                (List.map (\e15 -> (List.length [])) (List.map (\e16 -> 76) []))

            Nothing ->
                (List.map (\e17 -> (v10 + e17)) (List.map (\e18 -> e18) []))

    else
        let
            l19 =
                v10
        in
        [ 99, ({ a = 13, b = "s62" }).a ]
