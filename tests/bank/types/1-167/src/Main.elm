-- expect: reject types
-- expect-region: 18:28-18:29
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> String -> R
v3 p1 p2 =
    if (not (not (False && 1))) then
        { a = ({ a = 50, b = "s31" }).a, b = (String.fromInt 38) }

    else
        { a = 26, b = ({ a = 14, b = "s1" }).b }


v4 : U
v4 =
    case (A (24 + 35)) of
        A n5 ->
            case (A ({ a = 11, b = "s70" }).a) of
                A n7 ->
                    (B (String.fromInt 5))

                B s8 ->
                    C

                C ->
                    (B "s19")

        B s6 ->
            (A (List.length []))

        C ->
            (B ("s81" ++ "s58"))


v10 : Maybe String -> U
v10 p9 =
    v4


v11 : List Int
v11 =
    []
