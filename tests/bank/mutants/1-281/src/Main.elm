-- expect: reject patterns
-- expect-region: 23:5-25:39
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    (A 99)


v2 : Bool
v2 =
    case Nothing of
        Nothing ->
            ((25 == 27) && (not True))


v4 =
    if (False && True) then
        case (Just ("s96" ++ "s78")) of
            Just x5 ->
                ({ a = 14, b = x5 }).b

            Nothing ->
                "s37"

    else
        if True then
            case (A (String.length "s32")) of
                A n6 ->
                    ({ a = 90, b = "s15" }).b

                B s7 ->
                    ({ a = 86, b = "s93" }).b

                C ->
                    "s55"

        else
            case Nothing of
                Just x8 ->
                    x8

                Nothing ->
                    ({ a = 26, b = "s91" }).b


v11 p9 p10 =
    (66 + (List.length []))
