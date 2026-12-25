-- expect: reject types
-- expect-region: 38:35-38:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Int -> Int
v3 p1 p2 =
    if (44 == p2) then
        if (False && (59 < p2)) then
            37

        else
            (List.length [])

    else
        case C of
            A n4 ->
                52

            B s5 ->
                (String.length (s5 ++ "s87"))

            C ->
                ((String.length "s31") + p2)


v6 =
    (String.fromInt (v3 ("s63" ++ 1) 97))


v7 =
    v6


v10 : R -> Int -> Int
v10 p8 p9 =
    p9


v13 : String -> List Int -> R
v13 p11 p12 =
    let
        l14 =
            case (Just p11) of
                Just x15 ->
                    (Just (String.fromInt 38))

                Nothing ->
                    Nothing
    in
    case l14 of
        Just x16 ->
            let
                l17 =
                    (A (List.length []))
            in
            case (B "s35") of
                A n18 ->
                    { a = (String.length "s32"), b = ({ a = 49, b = "s6" }).b }

                B s19 ->
                    { a = 58, b = s19 }

                C ->
                    { a = (v10 { a = 78, b = "s75" } 63), b = v7 }

        Nothing ->
            case (Just v7) of
                Just x20 ->
                    { a = 21, b = v6 }

                Nothing ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }


v23 p21 p22 =
    if (not (33 == 48)) then
        { a = 41, b = p22 }

    else
        { a = 99, b = v6 }
