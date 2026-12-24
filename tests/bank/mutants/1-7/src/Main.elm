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


v2 : Int -> Maybe String
v2 p1 =
    case (B "s71") of
        A n3 ->
            case C of
                A n5 ->
                    Nothing

                B s6 ->
                    Nothing

                C ->
                    (Just "s42")

        B s4 ->
            (Just s4)

        C ->
            (Just ({ a = 64, b = "s25" }).b)


v7 =
    case (v2 (List.length ][)) of
        Just x8 ->
            let
                l9 =
                    x8
            in
            case (v2 61) of
                Just x10 ->
                    (not (49 == 89))

                Nothing ->
                    True

        Nothing ->
            (not (95 < 74))


v13 p11 p12 =
    "s31"


v14 : Bool
v14 =
    ((String.length "s83") < 48)


v16 p15 =
    (40 :: [])
