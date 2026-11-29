-- expect: reject types
-- expect-region: 39:35-39:38
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> List Int -> String
v3 p1 p2 =
    ({ a = 3, b = "s65" }).b


v6 p4 p5 =
    { a = (String.length "s89"), b = p5 }


v9 : String -> U -> U
v9 p7 p8 =
    if (not False) then
        (A 53)

    else
        case (A ({ a = 59, b = "s60" }).a) of
            A n10 ->
                (A n10)

            B s11 ->
                C

            C ->
                (B (v3 { a = (8 + "x"), b = "s41" } []))


v13 p12 =
    (B p12)


v14 : List Int
v14 =
    let
        l15 =
            (({ a = 96, b = "s70" }).a + (String.length "s14"))
    in
    (List.map (\e16 -> (l15 + e16)) (List.map (\e17 -> e17) []))


v20 : Int -> Int -> Bool
v20 p18 p19 =
    (not False)


v23 p21 p22 =
    case C of
        A n24 ->
            Nothing

        B s25 ->
            case (A (30 + 10)) of
                A n26 ->
                    (Just (p22 ++ "s19"))

                B s27 ->
                    (Just ("s57" ++ s25))

                C ->
                    Nothing

        C ->
            if (False && (87 < 31)) then
                (Just ("s11" ++ p22))

            else
                (Just "s74")
