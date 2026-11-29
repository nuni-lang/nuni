-- expect: reject types
-- expect-region: 23:5-23:15
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> U -> String
v3 p1 p2 =
    p1


v6 : U -> Int -> R
v6 p4 p5 =
    { a = p5 }


v9 : Maybe String -> String -> Maybe String
v9 p7 p8 =
    p7


v10 : Bool
v10 =
    let
        l11 =
            [ 91, 23 ]
    in
    if ((True && True) && (True && False)) then
        if False then
            case (B (v3 "s18" C)) of
                A n12 ->
                    ((List.length []) == 4)

                B s13 ->
                    ((4 + 83) < 81)

                C ->
                    (37 == (78 + 64))

        else
            case C of
                A n14 ->
                    False

                B s15 ->
                    (82 < (73 + 47))

                C ->
                    (not (47 == 87))

    else
        case Nothing of
            Just x16 ->
                (not (not True))

            Nothing ->
                False


v19 p17 p18 =
    let
        l20 =
            5
    in
    (v6 (B "s18") ({ a = l20, b = "s75" }).a)


v22 : Bool -> String
v22 p21 =
    case Nothing of
        Just x23 ->
            x23

        Nothing ->
            case (B (String.fromInt 82)) of
                A n24 ->
                    ({ a = 29, b = "s20" }).b

                B s25 ->
                    ({ a = 37, b = "s27" }).b

                C ->
                    "s44"
