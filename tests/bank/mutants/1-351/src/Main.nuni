-- expect: reject types
-- expect-region: 17:13-17:14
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
    case (B 0) of
        A n4 ->
            case C of
                A n6 ->
                    (False && (False && False))

                B s7 ->
                    False

                C ->
                    False

        B s5 ->
            if ((True && True) && (True && False)) then
                ((String.length "s5") == (78 + 18))

            else
                ((List.length []) == (String.length s5))

        C ->
            if ((4 + 83) < 81) then
                (37 == (78 + 64))

            else
                (False && (67 < 82))


v9 p8 =
    8


v11 : R -> R
v11 p10 =
    p10


v14 : Maybe String -> R -> Int
v14 p12 p13 =
    (p13).a


v16 : Int -> Int
v16 p15 =
    (List.length (23 :: []))


v17 : U
v17 =
    C
