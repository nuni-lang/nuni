-- expect: reject syntax
-- expect-region: 71:8-71:9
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
            { p1 | a = (87 + 37) }
    in
    { p1 | a = 53 }


v5 : R -> U
v5 p4 =
    case C of
        A n6 ->
            case (Just ("s1" ++ "s48")) of
                Just x8 ->
                    C

                Nothing ->
                    C

        B s7 ->
            if True then
                (B (p4).b)

            else
                (B s7)

        C ->
            C


v11 p9 p10 =
    C


v13 : R -> R
v13 p12 =
    p12


v16 : Maybe String -> R -> Int
v16 p14 p15 =
    (String.length "s27")


v17 =
    case (A ({ a = 18, b = "s0" }).a) of
        A n18 ->
            case (Just "s90") of
                Just x20 ->
                    n18

                Nothing ->
                    58

       B s19 ->
            if True then
                45

            else
                ({ a = 52, b = s19 }).a

        C ->
            ((v2 { a = 34, b = "s90" })).a
