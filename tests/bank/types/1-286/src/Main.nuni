-- expect: reject types
-- expect-region: 27:54-27:55
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    let
        l2 =
            if ((String.length "s48") < (26 + 5)) then
                []

            else
                (18 :: (List.map (\e3 -> e3) []))
    in
    if (({ a = 65, b = "s7" }).a == 3) then
        [ (List.length []), (String.length ("s70" ++ 1)) ]

    else
        case (B "s25") of
            A n4 ->
                l2

            B s5 ->
                [ ({ a = 59, b = "s17" }).a, 39 ]

            C ->
                l2


v7 : Bool -> Maybe String
v7 p6 =
    (Just (String.fromInt 25))


v9 p8 =
    if False then
        (p8).a

    else
        (List.length [ 45, 28 ])


v11 p10 =
    { a = (p10 + 16), b = (String.fromInt 99) }


v14 : List Int -> R -> Bool
v14 p12 p13 =
    if ((v9 { p13 | a = 48 }) < (v9 { a = 45, b = "s82" })) then
        if False then
            ((False && False) && (True && True))

        else
            ((False && True) && True)

    else
        True


v17 p15 p16 =
    p16
