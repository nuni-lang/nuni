-- expect: reject types
-- expect-region: 58:13-58:31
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
    (B (String.fromInt 7))


v4 p3 =
    case C of
        A n5 ->
            case (Just (String.fromInt 44)) of
                Just x7 ->
                    50

                Nothing ->
                    n5

        B s6 ->
            if (not p3) then
                (List.length [ 59, 66 ])

            else
                71

        C ->
            case (Just "s98") of
                Just x8 ->
                    (List.length (List.map (\e9 -> 95) []))

                Nothing ->
                    (List.length [])


v12 : U -> U -> U
v12 p10 p11 =
    (A (v4 True))


v13 : R
v13 =
    case (Just "s17") of
        Just x14 ->
            { a = (70 + 47), b = ("s82" ++ "s73") }

        Nothing ->
            { a = (v4 False) }
