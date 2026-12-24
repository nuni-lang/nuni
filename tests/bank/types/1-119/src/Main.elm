-- expect: reject types
-- expect-region: 34:19-34:20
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
    False


v4 : U -> Bool -> Bool
v4 p2 p3 =
    if ((41 == 54) && (False && p3)) then
        case C of
            A n5 ->
                (False && True)

            B s6 ->
                p3

            C ->
                True

    else
        if (v1 && 1) then
            v1

        else
            if v1 then
                v1

            else
                (False && (True && True))


v9 : Int -> U -> Int
v9 p7 p8 =
    if (v4 C (v4 p8 True)) then
        ((List.length []) + (List.length []))

    else
        p7
