-- expect: reject types
-- expect-region: 27:26-27:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> Bool -> Bool
v3 p1 p2 =
    if ((41 == 54) && (False && p2)) then
        case C of
            A n4 ->
                (False && True)

            B s5 ->
                p2

            C ->
                (True && 1)

    else
        if p2 then
            p2

        else
            if p2 then
                p2

            else
                (False && (True && True))


v8 : Int -> U -> Int
v8 p6 p7 =
    if (not (v3 C False)) then
        p6

    else
        (String.length (String.fromInt 70))


v10 : Maybe String -> List Int
v10 p9 =
    [ (v8 19 C), 68 ]


v13 p11 p12 =
    (v10 Nothing)


v15 p14 =
    case Nothing of
        Just x16 ->
            { a = 80, b = x16 }

        Nothing ->
            case (B ({ a = 92, b = "s73" }).b) of
                A n17 ->
                    { a = (61 + n17), b = ({ a = 48, b = "s79" }).b }

                B s18 ->
                    { a = (v8 36 C), b = "s94" }

                C ->
                    { a = (v8 91 C), b = "s66" }


v19 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))


v22 : List Int -> Bool -> Int
v22 p20 p21 =
    let
        l23 =
            (Just (String.fromInt 19))
    in
    if p21 then
        if (not False) then
            (List.length [])

        else
            case C of
                A n24 ->
                    n24

                B s25 ->
                    (v8 (v8 41 C) (A 97))

                C ->
                    (List.length (List.map (\e26 -> e26) []))

    else
        case C of
            A n27 ->
                (v8 51 (B v19))

            B s28 ->
                23

            C ->
                ({ a = 4, b = v19 }).a
