-- expect: reject types
-- expect-region: 17:26-17:29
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
    ((List.length ([] ++ "x")) :: (List.map (\e2 -> 18) []))


v5 : R -> Maybe String -> Maybe String
v5 p3 p4 =
    (Just ({ a = 10, b = "s18" }).b)


v6 =
    case (v5 { a = 37, b = "s36" } (Just "s49")) of
        Just x7 ->
            let
                l8 =
                    (List.length (List.map (\e9 -> 6) []))
            in
            case (B x7) of
                A n10 ->
                    n10

                B s11 ->
                    ({ a = 6, b = "s58" }).a

                C ->
                    ({ a = 46, b = x7 }).a

        Nothing ->
            80


v12 =
    case (B ({ a = 73, b = "s70" }).b) of
        A n13 ->
            ((List.length []) :: (List.map (\e15 -> e15) []))

        B s14 ->
            []

        C ->
            []


v18 p16 p17 =
    v6


v20 p19 =
    ((String.fromInt 31) ++ ({ a = 82, b = "s4" }).b)


v21 =
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (v20 { a = v6, b = "s48" })

        else
            (v20 { a = v6, b = "s41" })

    else
        ({ a = 15, b = "s13" }).b
