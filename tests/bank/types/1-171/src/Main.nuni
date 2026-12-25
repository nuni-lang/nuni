-- expect: reject types
-- expect-region: 18:16-18:19
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> R
v2 p1 =
    { a = (7 + "x"), b = "s26" }


v5 p3 p4 =
    let
        l6 =
            let
                l7 =
                    C
            in
            case Nothing of
                Just x8 ->
                    "s79"

                Nothing ->
                    ((v2 [])).b
    in
    case (A (24 + 35)) of
        A n9 ->
            case (A ({ a = 94, b = "s49" }).a) of
                A n11 ->
                    (not (65 < n11))

                B s12 ->
                    True

                C ->
                    False

        B s10 ->
            case (Just (p4).b) of
                Just x13 ->
                    False

                Nothing ->
                    (False && (21 < 21))

        C ->
            (87 < (String.length "s15"))


v15 : R -> List Int
v15 p14 =
    ((61 + 38) :: (List.map (\e16 -> 33) []))


v19 : U -> Int -> U
v19 p17 p18 =
    p17


v22 p20 p21 =
    66


v23 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))


v26 : List Int -> Bool -> Int
v26 p24 p25 =
    let
        l27 =
            (Just (String.fromInt 19))
    in
    if p25 then
        if (not False) then
            (List.length [])

        else
            case C of
                A n28 ->
                    n28

                B s29 ->
                    (v22 (v19 C 41) (List.map (\e30 -> 90) []))

                C ->
                    ({ a = 86, b = "s93" }).a

    else
        ({ a = 67, b = "s51" }).a
