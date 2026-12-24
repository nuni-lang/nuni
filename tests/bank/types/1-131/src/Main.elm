-- expect: reject types
-- expect-region: 17:17-17:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    { a = (41 + "x"), b = (String.fromInt 75) }


v5 p3 p4 =
    case C of
        A n6 ->
            (not (True && False))

        B s7 ->
            case (A p4) of
                A n8 ->
                    False

                B s9 ->
                    True

                C ->
                    ((89 == p3) && (not True))

        C ->
            True


v11 : U -> U
v11 p10 =
    (A (List.length []))


v13 : Int -> R
v13 p12 =
    { a = (String.length "s10"), b = "s50" }


v15 p14 =
    (v5 (41 + 49) (11 + 70))
