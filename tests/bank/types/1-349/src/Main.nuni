-- expect: reject types
-- expect-region: 31:36-31:37
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Maybe String -> R
v3 p1 p2 =
    { a = ({ a = 91, b = p1 }).a, b = p1 }


v4 : Bool
v4 =
    let
        l5 =
            [ 91, 23 ]
    in
    if ((True && True) && (True && False)) then
        if False then
            case (B ("s78" ++ "s18")) of
                A n6 ->
                    ((82 == 73) && 1)

                B s7 ->
                    True

                C ->
                    (1 == 4)

        else
            let
                l8 =
                    C
            in
            case (Just "s37") of
                Just x9 ->
                    (64 == ({ a = 90, b = x9 }).a)

                Nothing ->
                    ((80 == 73) && (94 < 8))

    else
        ((False && True) && (not True))


v12 p10 p11 =
    Nothing


v13 =
    case (A 52) of
        A n14 ->
            case (A ({ a = n14, b = "s75" }).a) of
                A n16 ->
                    82

                B s17 ->
                    (21 + (n14 + 52))

                C ->
                    84

        B s15 ->
            ((v3 "s90" Nothing)).a

        C ->
            let
                l18 =
                    (String.fromInt 21)
            in
            44


v20 p19 =
    (List.length [])
