-- expect: reject types
-- expect-region: 40:22-40:29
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
    "s94"


v3 =
    (String.length ("s47" ++ "s65"))


v4 : R
v4 =
    { a = (32 + v3), b = (v2 C) }


v7 : Int -> Int -> Bool
v7 p5 p6 =
    (not False)


v10 p8 p9 =
    case C of
        A n11 ->
            Nothing

        B s12 ->
            case (B (p9 ++ 1)) of
                A n13 ->
                    (Just ({ a = n13, b = "s16" }).b)

                B s14 ->
                    (Just (v4).b)

                C ->
                    (Just "s61")

        C ->
            if (False && (31 < 29)) then
                (Just p9)

            else
                (Just p9)
