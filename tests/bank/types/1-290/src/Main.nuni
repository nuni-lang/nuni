-- expect: reject types
-- expect-region: 19:27-19:28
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
    case (B (String.fromInt 5)) of
        A n4 ->
            if ((False && 1) && (False && False)) then
                p1

            else
                []

        B s5 ->
            let
                l6 =
                    (Just s5)
            in
            p1

        C ->
            (List.map (\e7 -> (List.length [])) [])


v8 : Int
v8 =
    case (B (String.fromInt 59)) of
        A n9 ->
            case Nothing of
                Just x11 ->
                    12

                Nothing ->
                    61

        B s10 ->
            (List.length [])

        C ->
            (List.length [])


v13 p12 =
    if False then
        (35 + v8)

    else
        let
            l14 =
                []
        in
        if False then
            let
                l15 =
                    "s31"
            in
            (v8 + ({ a = v8, b = l15 }).a)

        else
            (String.length ("s60" ++ "s67"))
