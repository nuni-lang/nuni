-- expect: reject types
-- expect-region: 19:29-19:30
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
    case C of
        A n4 ->
            ((not False) && 1)

        B s5 ->
            let
                l6 =
                    False
            in
            l6

        C ->
            case C of
                A n7 ->
                    (not (not False))

                B s8 ->
                    (p1 == (List.length []))

                C ->
                    (not True)


v10 : U -> U
v10 p9 =
    (A (List.length []))


v12 : Int -> R
v12 p11 =
    { a = (10 + p11), b = "s17" }
