-- expect: reject types
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> U
v2 p1 =
    case C of
        A n3 ->
            case (Just ("s1" ++ "s48")) of
                Just x5 ->
                    C

                Nothing ->
                    C

        B s4 ->
            if True then
                (B (p1).b)

            else
                (B s4)

        C ->
            C


v8 p6 p7 =
    C


v10 : R -> R
v10 p9 =
    p9


v13 : Maybe String -> R -> Int
v13 p11 p12 =
    (String.length "s27")


v14 =
    case (A ({ a = 18, b = "s0" }).a) of
        A n15 ->
            case (Just "s90") of
                Just x17 ->
                    n15

                Nothing ->
                    58

        B s16 ->
            if True then
                45

            else
                ({ a = 52, b = s16 }).a

        C ->
            ((v10 { a = 34, b = "s90" })).a


v20 p18 p19 =
    case C of
        A n21 ->
            case C of
                A n23 ->
                    (Just ("s49" ++ "s3"))

                B s24 ->
                    (Just s24)

                C ->
                    (Just ("s96" ++ "s94"))

        B s22 ->
            case C of
                A n25 ->
                    (Just 0)

                B s26 ->
                    (Just (String.fromInt 44))

                C ->
                    (Just "s37")

        C ->
            (Just "s49")
