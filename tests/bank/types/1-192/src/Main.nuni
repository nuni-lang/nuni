-- expect: reject types
-- expect-region: 32:35-32:36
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
    (List.map (\e3 -> ({ a = 9, b = "s24" }).a) [ 53, 61 ])


v5 p4 =
    (String.fromInt 87)


v7 p6 =
    case C of
        A n8 ->
            case (A 84) of
                A n10 ->
                    (Just "s60")

                B s11 ->
                    (Just (s11 ++ 1))

                C ->
                    (Just (v5 "s71"))

        B s9 ->
            Nothing

        C ->
            Nothing
