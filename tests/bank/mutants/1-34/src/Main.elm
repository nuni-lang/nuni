-- expect: reject types
-- expect-region: 19:34-19:35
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
    let
        l4 =
            case (A ({ b = p2 }).a) of
                A n5 ->
                    p1

                B s6 ->
                    p1

                C ->
                    [ (3 + 18), ({ a = 3, b = "s67" }).a ]
    in
    case C of
        A n7 ->
            Nothing

        B s8 ->
            (Just (String.fromInt 53))

        C ->
            case C of
                A n9 ->
                    Nothing

                B s10 ->
                    (Just (String.fromInt 98))

                C ->
                    Nothing


v13 p11 p12 =
    (String.fromInt p12)


v15 : U -> Maybe String
v15 p14 =
    Nothing


v17 p16 =
    case (v3 [ 75, 16 ] (v13 50 79)) of
        Just x18 ->
            if (True && (25 == 54)) then
                (78 == 3)

            else
                True

        Nothing ->
            case (v15 (B "s27")) of
                Just x19 ->
                    (not (14 < 76))

                Nothing ->
                    (not (72 < 16))


v20 =
    ({ a = 79, b = "s61" }).a


v21 : Int
v21 =
    v20
