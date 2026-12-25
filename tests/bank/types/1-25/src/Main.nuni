-- expect: reject types
-- expect-region: 35:27-35:30
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    case (A ({ a = 41, b = "s19" }).a) of
        A n3 ->
            case (Just "s50") of
                Just x5 ->
                    (List.map (\e6 -> 44) [])

                Nothing ->
                    [ n3, 47 ]

        B s4 ->
            case (Just s4) of
                Just x7 ->
                    []

                Nothing ->
                    [ (List.length []), (String.length s4) ]

        C ->
            [ ({ a = (9 + "x"), b = "s15" }).a, ({ a = 87, b = "s5" }).a ]


v9 p8 =
    (List.map (\e10 -> 56) (v2 C))


v12 p11 =
    if True then
        let
            l13 =
                ({ a = 83, b = "s59" }).b
        in
        if False then
            (String.length (String.fromInt 94))

        else
            2

    else
        case p11 of
            A n14 ->
                (String.length ("s32" ++ "s99"))

            B s15 ->
                ({ a = 78, b = "s41" }).a

            C ->
                (String.length (String.fromInt 73))
