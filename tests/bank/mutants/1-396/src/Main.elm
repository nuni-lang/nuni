-- expect: reject types
-- expect-region: 31:26-31:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> Int
v2 p1 =
    13


v4 p3 =
    { a = (93 + 48), b = p3 }


v5 =
    ((v2 []) == ({ a = 31, b = "s39" }).a)


v7 : List Int -> R
v7 p6 =
    { a = (String.length 0), b = "s64" }


v8 : R
v8 =
    case (B (String.fromInt 65)) of
        A n9 ->
            { a = 40, b = ("s23" ++ "s0") }

        B s10 ->
            { a = ({ a = 94, b = s10 }).a, b = ({ a = 89, b = "s71" }).b }

        C ->
            { a = ({ a = 91, b = "s6" }).a, b = "s29" }


v11 =
    let
        l12 =
            case (A (v2 [])) of
                A n13 ->
                    { a = (v2 []), b = ("s20" ++ "s8") }

                B s14 ->
                    { v8 | a = (v2 []) }

                C ->
                    (v4 "s14")
    in
    v5


v16 p15 =
    let
        l17 =
            ("s44" ++ (String.fromInt 70))
    in
    l17
