-- expect: reject types
-- expect-region: 31:12-31:13
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Int -> Int
v3 p1 p2 =
    let
        l4 =
            False
    in
    (String.length ("s60" ++ "s67"))


v5 : Bool
v5 =
    True


v6 =
    (v5 && 1)


v9 p7 p8 =
    let
        l10 =
            case (Just ("s77" ++ "s89")) of
                Just x11 ->
                    (A (v3 { a = 89, b = x11 } 58))

                Nothing ->
                    (B ({ a = 50, b = "s51" }).b)
    in
    case Nothing of
        Just x12 ->
            p8

        Nothing ->
            []


v13 : U
v13 =
    if False then
        (B "s56")

    else
        let
            l14 =
                (Just ("s6" ++ "s4"))
        in
        (B (String.fromInt 21))


v16 : Int -> R
v16 p15 =
    { a = ({ a = 8, b = "s2" }).a, b = (String.fromInt p15) }


v17 =
    case (Just ("s47" ++ "s24")) of
        Just x18 ->
            []

        Nothing ->
            if v6 then
                (v9 83 (List.map (\e19 -> e19) []))

            else
                (v9 (70 + 83) (v9 98 []))
