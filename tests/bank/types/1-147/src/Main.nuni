-- expect: reject types
-- expect-region: 35:34-35:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> R
v2 p1 =
    let
        l3 =
            C
    in
    case l3 of
        A n4 ->
            p1

        B s5 ->
            case (Just s5) of
                Just x6 ->
                    { a = 8, b = s5 }

                Nothing ->
                    p1

        C ->
            case (Just ("s39" ++ 1)) of
                Just x7 ->
                    { a = (List.length []), b = ("s22" ++ x7) }

                Nothing ->
                    { p1 | a = (List.length []) }


v10 : Bool -> R -> List Int
v10 p8 p9 =
    let
        l11 =
            Nothing
    in
    case (A (String.length "s63")) of
        A n12 ->
            if (not (not False)) then
                []

            else
                [ n12, n12 ]

        B s13 ->
            case (Just ("s58" ++ "s49")) of
                Just x14 ->
                    [ (List.length []), 21 ]

                Nothing ->
                    [ (String.length s13), (String.length "s15") ]

        C ->
            let
                l15 =
                    ((String.length "s44") < (String.length "s38"))
            in
            case (Just ("s79" ++ "s53")) of
                Just x16 ->
                    [ (59 + 78), 85 ]

                Nothing ->
                    [ (p9).a, (List.length []) ]


v19 : U -> Bool -> Int
v19 p17 p18 =
    (List.length (v10 False { a = 27, b = "s82" }))


v20 =
    (({ a = 19, b = "s60" }).a == (v19 C True))


v23 : String -> R -> R
v23 p21 p22 =
    { a = (v19 C v20), b = p21 }
