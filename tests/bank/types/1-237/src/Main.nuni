-- expect: reject types
-- expect-region: 31:23-31:26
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
    case (Just (String.fromInt 60)) of
        Just x2 ->
            ((String.length x2) < 75)

        Nothing ->
            (({ a = 39, b = "s92" }).a < (List.length []))


v4 : String -> Bool
v4 p3 =
    if v1 then
        ((String.length "s44") == (59 + 78))

    else
        (({ a = (62 + "x"), b = p3 }).a < 27)


v6 : Bool -> R
v6 p5 =
    { a = (31 + 35), b = (String.fromInt 27) }


v9 p7 p8 =
    (({ a = 19, b = "s7" }).a :: [])


v12 : R -> Bool -> String
v12 p10 p11 =
    case Nothing of
        Just x13 ->
            ((v6 p11)).b

        Nothing ->
            if True then
                "s68"

            else
                (("s32" ++ "s48") ++ ({ p10 | a = 13 }).b)


v16 : String -> List Int -> R
v16 p14 p15 =
    case C of
        A n17 ->
            (v6 False)

        B s18 ->
            case C of
                A n19 ->
                    { a = n19, b = ({ a = 4, b = p14 }).b }

                B s20 ->
                    { a = (44 + 87), b = ({ a = 92, b = "s18" }).b }

                C ->
                    { a = (List.length []), b = p14 }

        C ->
            if v1 then
                { a = 83, b = p14 }

            else
                (v6 (v4 "s55"))
