-- expect: reject types
-- expect-region: 36:84-36:87
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> R -> R
v3 p1 p2 =
    p2


v5 p4 =
    []


v7 : Int -> List Int
v7 p6 =
    if ((not True) && (False && True)) then
        (v5 C)

    else
        case (A (String.length "s68")) of
            A n8 ->
                (v5 C)

            B s9 ->
                (List.map (\e10 -> (List.length [])) (List.map (\e11 -> 91) ([] ++ "x")))

            C ->
                []


v14 : U -> R -> String
v14 p12 p13 =
    let
        l15 =
            let
                l16 =
                    [ 91, 23 ]
            in
            if ((True && True) && (True && False)) then
                (({ a = 76, b = "s92" }).b ++ ("s53" ++ "s24"))

            else
                ((v3 4 { a = 1, b = "s48" })).b
    in
    if True then
        ((p13).b ++ l15)

    else
        ((String.fromInt 73) ++ ("s20" ++ "s87"))
