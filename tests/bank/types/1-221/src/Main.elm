-- expect: reject types
-- expect-region: 26:37-26:38
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> R -> U
v3 p1 p2 =
    C


v4 : Bool
v4 =
    if (not (False && False)) then
        case (Just "s47") of
            Just x5 ->
                ((True && False) && 1)

            Nothing ->
                ((String.length "s65") < (String.length "s75"))

    else
        (({ a = 39, b = "s92" }).a < (List.length []))


v7 : String -> Bool
v7 p6 =
    if v4 then
        ((String.length "s44") == (59 + 78))

    else
        (({ a = 62, b = p6 }).a < 27)


v9 : Bool -> R
v9 p8 =
    { a = (31 + 35), b = (String.fromInt 27) }


v12 p10 p11 =
    (({ a = 19, b = "s7" }).a :: [])


v15 : R -> Bool -> String
v15 p13 p14 =
    case Nothing of
        Just x16 ->
            ((v9 p14)).b

        Nothing ->
            if True then
                "s68"

            else
                (("s32" ++ "s48") ++ ({ p13 | a = 13 }).b)


v19 : String -> List Int -> R
v19 p17 p18 =
    case C of
        A n20 ->
            (v9 False)

        B s21 ->
            case C of
                A n22 ->
                    { a = n22, b = ({ a = 4, b = p17 }).b }

                B s23 ->
                    { a = (44 + 87), b = ({ a = 92, b = "s18" }).b }

                C ->
                    { a = (List.length []), b = p17 }

        C ->
            if v4 then
                { a = 83, b = p17 }

            else
                (v9 (v7 "s55"))
