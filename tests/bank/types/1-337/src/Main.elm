-- expect: reject types
-- expect-region: 36:44-36:45
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Int -> Maybe String
v3 p1 p2 =
    case (A 41) of
        A n4 ->
            (Just ({ p1 | a = 55 }).b)

        B s5 ->
            Nothing

        C ->
            (Just ("s55" ++ "s14"))


v6 =
    case (Just "s26") of
        Just x7 ->
            let
                l8 =
                    (({ a = 42, b = "s4" }).a + 66)
            in
            (l8 < (String.length ("s92" ++ 1)))

        Nothing ->
            False


v10 : R -> U
v10 p9 =
    case C of
        A n11 ->
            case (Just "s1") of
                Just x13 ->
                    C

                Nothing ->
                    C

        B s12 ->
            let
                l14 =
                    C
            in
            case (v3 { p9 | a = 93 } 90) of
                Just x15 ->
                    C

                Nothing ->
                    l14

        C ->
            if v6 then
                (A (47 + 87))

            else
                (B ("s97" ++ "s50"))


v16 =
    (Just ("s27" ++ "s62"))
