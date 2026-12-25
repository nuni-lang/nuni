-- expect: reject types
-- expect-region: 27:33-27:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    (({ a = 19, b = "s7" }).a :: [])


v6 : R -> Bool -> String
v6 p4 p5 =
    case Nothing of
        Just x7 ->
            ({ p4 | a = 41 }).b

        Nothing ->
            case (A (57 + (68 + "x"))) of
                A n8 ->
                    (("s32" ++ "s48") ++ ({ p4 | a = 55 }).b)

                B s9 ->
                    s9

                C ->
                    ({ p4 | a = 18 }).b


v12 p10 p11 =
    case (Just "s0") of
        Just x13 ->
            (Just ("s47" ++ "s21"))

        Nothing ->
            if False then
                (Just (v6 { a = 18, b = "s24" } True))

            else
                (Just p10)


v16 : Maybe String -> List Int -> Maybe String
v16 p14 p15 =
    if True then
        (v12 ("s64" ++ "s93") True)

    else
        (v12 ("s47" ++ "s93") True)


v18 : R -> R
v18 p17 =
    p17
