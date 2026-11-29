-- expect: reject types
-- expect-region: 24:41-24:42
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
    (A 22)


v4 : R
v4 =
    case (Just "s17") of
        Just x5 ->
            { a = ({ a = 96, b = (x5 ++ 1) }).a, b = ("s82" ++ "s73") }

        Nothing ->
            { a = (35 + 91), b = ("s97" ++ "s79") }


v8 : Int -> Bool -> Int
v8 p6 p7 =
    p6


v11 p9 p10 =
    case C of
        A n12 ->
            Nothing

        B s13 ->
            case (A (List.length [])) of
                A n14 ->
                    (Just (String.fromInt n14))

                B s15 ->
                    (Just ({ a = 95, b = s13 }).b)

                C ->
                    (Just "s61")

        C ->
            if ((v8 49 True) == 87) then
                (Just (String.fromInt 85))

            else
                Nothing
