-- expect: reject types
-- expect-region: 45:21-45:24
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    32


v4 p2 p3 =
    if (not (v1 == v1)) then
        []

    else
        case (Just "s17") of
            Just x5 ->
                ((v1 + 14) :: [])

            Nothing ->
                (List.map (\e6 -> (v1 + e6)) (List.map (\e7 -> e7) []))


v10 : Int -> Int -> Bool
v10 p8 p9 =
    (not False)


v13 p11 p12 =
    case C of
        A n14 ->
            Nothing

        B s15 ->
            case (A "x") of
                A n16 ->
                    (Just p12)

                B s17 ->
                    (Just (String.fromInt 1))

                C ->
                    (Just p12)

        C ->
            if ((57 < v1) && True) then
                (Just ("s49" ++ "s73"))

            else
                (Just (String.fromInt 85))
