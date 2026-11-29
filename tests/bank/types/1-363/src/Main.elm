-- expect: reject types
-- expect-region: 26:49-26:50
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    case (Just p2) of
        Just x4 ->
            let
                l5 =
                    (({ a = 42, b = "s4" }).a + 66)
            in
            { a = (37 + 5), b = p2 }

        Nothing ->
            case (Just ({ a = 58, b = ("s13" ++ 1) }).b) of
                Just x6 ->
                    { a = (89 + 1), b = x6 }

                Nothing ->
                    { a = 6, b = p2 }


v9 p7 p8 =
    let
        l10 =
            (B "s82")
    in
    if ((String.length "s94") < (47 + 87)) then
        case Nothing of
            Just x11 ->
                (not (not True))

            Nothing ->
                False

    else
        (({ p8 | a = 59 }).a < ({ p8 | a = 77 }).a)


v14 p12 p13 =
    let
        l15 =
            C
    in
    Nothing
