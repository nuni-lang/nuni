-- expect: reject types
-- expect-region: 23:33-23:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Bool -> String
v3 p1 p2 =
    case Nothing of
        Just x4 ->
            ({ p1 | a = 41 }).b

        Nothing ->
            case (A (57 + (68 + "x"))) of
                A n5 ->
                    (("s32" ++ "s48") ++ ({ p1 | a = 55 }).b)

                B s6 ->
                    s6

                C ->
                    ({ p1 | a = 18 }).b


v9 p7 p8 =
    case (Just "s0") of
        Just x10 ->
            (Just ("s47" ++ "s21"))

        Nothing ->
            if False then
                (Just (v3 { a = 18, b = "s24" } True))

            else
                (Just p7)


v13 : Maybe String -> List Int -> Maybe String
v13 p11 p12 =
    if True then
        (v9 ("s64" ++ "s93") True)

    else
        (v9 ("s47" ++ "s93") True)


v15 : R -> R
v15 p14 =
    p14


v18 : Maybe String -> R -> Int
v18 p16 p17 =
    (String.length "s27")


v19 =
    case (A 52) of
        A n20 ->
            case (A ({ a = 75, b = "s38" }).a) of
                A n22 ->
                    n20

                B s23 ->
                    n20

                C ->
                    n20

        B s21 ->
            case (B ("s84" ++ "s17")) of
                A n24 ->
                    (v18 (Just "s0") { a = n24, b = s21 })

                B s25 ->
                    3

                C ->
                    (v18 (Just "s54") { a = 68, b = "s79" })

        C ->
            29
