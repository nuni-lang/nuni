-- expect: reject types
-- expect-region: 19:20-19:21
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    if False then
        ((False && 1) && (False && True))

    else
        ((False && False) && True)


v3 p2 =
    (40 :: [])


v6 : String -> String -> Bool
v6 p4 p5 =
    case (B p5) of
        A n7 ->
            v1

        B s8 ->
            let
                l9 =
                    (Just p4)
            in
            case (A (37 + 5)) of
                A n10 ->
                    v1

                B s11 ->
                    ((41 == 54) && (False && v1))

                C ->
                    v1

        C ->
            case (B "s63") of
                A n12 ->
                    True

                B s13 ->
                    v1

                C ->
                    True


v16 : Int -> R -> Maybe String
v16 p14 p15 =
    case C of
        A n17 ->
            if (v6 "s7" "s26") then
                (Just ("s0" ++ "s31"))

            else
                (Just (String.fromInt 98))

        B s18 ->
            case Nothing of
                Just x19 ->
                    Nothing

                Nothing ->
                    (Just ({ a = 18, b = "s1" }).b)

        C ->
            (Just ("s24" ++ "s35"))
