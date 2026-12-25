-- expect: reject syntax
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
    [ ({ a = 3, b = "s65" }).a, (String.length "s31") ]


v2 : String
v2 =
    let
        l3 =
            (97 < 34)
    in
    case (B ("s80" ++ "s92")) of
        A n4 ->
            "s63"

        B s5 ->
            ({ a = 53, b = s5 }).b

        C ->
            let
                l6 =
                    { a = 59, b = ("s71" ++ "s30") }
            in
            "s98"


v7 =
    { a = 58, b = v2 }


v10 p8 p9 =
    if (not (37 == 78)) then then
        case Nothing of
            Just x11 ->
                v1

            Nothing ->
                v1

    else
        (List.map (\e12 -> e12) [ 24, 82 ])


v15 : Bool -> Int -> R
v15 p13 p14 =
    if True then
        v7

    else
        { v7 | a = p14 }


v18 p16 p17 =
    case C of
        A n19 ->
            Nothing

        B s20 ->
            case (B "s92") of
                A n21 ->
                    (Just ({ a = n21, b = "s16" }).b)

                B s22 ->
                    (Just (String.fromInt 95))

                C ->
                    Nothing

        C ->
            (Just "s61")
