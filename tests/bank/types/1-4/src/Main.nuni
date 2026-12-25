-- expect: reject types
-- expect-region: 32:31-32:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> String
v2 p1 =
    if (({ a = 41, b = "s92" }).a == (85 + 76)) then
        ({ a = 54, b = "s22" }).b

    else
        p1


v3 : Bool
v3 =
    ((not False) && (not True))


v6 : Int -> Bool -> U
v6 p4 p5 =
    if ((not p5) && (False && 1)) then
        case (Just "s3") of
            Just x7 ->
                (B x7)

            Nothing ->
                C

    else
        (B ({ a = p4, b = "s79" }).b)


v10 : Maybe String -> String -> U
v10 p8 p9 =
    C


v11 : Bool
v11 =
    let
        l12 =
            if (not v3) then
                (String.fromInt 59)

            else
                (v2 ("s98" ++ "s19"))
    in
    case (Just (v2 "s79")) of
        Just x13 ->
            if ((String.length "s25") < (92 + 37)) then
                v3

            else
                v3

        Nothing ->
            let
                l14 =
                    (String.length (String.fromInt 70))
            in
            ((String.length "s72") == 32)


v16 p15 =
    Nothing
