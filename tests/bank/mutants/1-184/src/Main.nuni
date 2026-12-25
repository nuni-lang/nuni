-- expect: reject patterns
-- expect-region: 62:17-62:25
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Bool -> String
v3 p1 p2 =
    (String.fromInt (String.length "s86"))


v5 p4 =
    (Just ("s24" ++ "s57"))


v7 : Bool -> U
v7 p6 =
    (B "s53")


v9 p8 =
    let
        l10 =
            (B ("s16" ++ "s68"))
    in
    if (not (not True)) then
        if (False && (38 == 58)) then
            "s69"

        else
            ({ a = 25, b = "s19" }).b

    else
        if True then
            if ((66 < 25) && (33 < 22)) then
                (v3 (String.length "s64") False)

            else
                (v3 (36 + 26) (34 == 8))

        else
            ({ a = 77, b = "s7" }).b


v13 : Maybe String -> List Int -> List Int
v13 p11 p12 =
    case C of
        A n14 ->
            case p11 of
                Just x16 ->
                    [ n14, 67 ]

                Just x16 ->
                    [ n14, n14 ]

                Nothing ->
                    [ n14, n14 ]

        B s15 ->
            (List.map (\e17 -> (List.length [])) [])

        C ->
            []
