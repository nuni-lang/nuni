-- expect: reject types
-- expect-region: 56:39-56:42
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (List.map (\e2 -> (e2 + e2)) (List.map (\e3 -> 49) []))


v5 p4 =
    Nothing


v6 =
    case C of
        A n7 ->
            if (({ a = 56, b = "s41" }).a < (57 + n7)) then
                []

            else
                [ n7, n7 ]

        B s8 ->
            let
                l9 =
                    { a = (14 + 21), b = ({ a = 51, b = "s95" }).b }
            in
            if False then
                v1

            else
                v1

        C ->
            case (Just "s47") of
                Just x10 ->
                    [ 36, 77 ]

                Nothing ->
                    v1


v12 p11 =
    let
        l13 =
            ("s44" ++ (String.fromInt "0"))
    in
    l13
