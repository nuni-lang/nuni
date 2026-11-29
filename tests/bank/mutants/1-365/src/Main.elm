-- expect: reject types
-- expect-region: 59:20-59:41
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
    let
        l2 =
            [ 91, 23 ]
    in
    if ((True && True) && (True && False)) then
        if False then
            case (B ("s78" ++ "s18")) of
                A n3 ->
                    ((List.length []) == 4)

                B s4 ->
                    ((4 + 83) < 81)

                C ->
                    (37 == (78 + 64))

        else
            case C of
                A n5 ->
                    False

                B s6 ->
                    (82 < (73 + 47))

                C ->
                    (not (47 == 87))

    else
        case Nothing of
            Just x7 ->
                (not (not True))

            Nothing ->
                False


v10 p8 p9 =
    let
        l11 =
            5
    in
    { a = 77, b = ({ a = 58, b = "s15" }).b_ }


v13 : List Int -> String
v13 p12 =
    "s48"
