-- expect: reject patterns
-- expect-region: 54:13-54:21
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> Int -> Bool
v3 p1 p2 =
    if False then
        case (A p2) of
            A n4 ->
                ((True && True) && p1)

            B s5 ->
                (p2 == 13)

            C ->
                (not p1)

    else
        p1


v8 p6 p7 =
    80


v10 p9 =
    ({ a = 48, b = "s56" }).b


v11 =
    (A 40)


v14 p12 p13 =
    if (True && True) then
        { a = (List.length []), b = p13 }

    else
        case Nothing of
            Just x15 ->
                { a = (String.length "s14"), b = x15 }

            Just x15 ->
                { a = 43, b = ({ a = 89, b = "s31" }).b }

            Nothing ->
                { a = 43, b = ({ a = 89, b = "s31" }).b }
