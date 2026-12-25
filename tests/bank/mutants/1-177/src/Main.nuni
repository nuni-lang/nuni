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


v1 : Int
v1 =
    case (Just ("s0" ++ "s31")) of
        Just x2 ->
            let
                l3 =
                    (x2 ++ ({ a = 14, b = "s1" }).b)
            in
            case Nothing of
                Just x4 ->
                    (String.length ({ a = 32, b = "s35" }).b)

                Nothing ->
                    ((String.length "s63") + ({ a = 70, b = "s19" }).a)

        Nothing ->
            case (A (String.length "s58")) of
                A n5 ->
                    n5

                B s6 ->
                    68

                C ->
                    21


v8 p7 =
    Nothing


v9 =
    { a = 46, b = "s21" }


v10 : List Int
v10 =
    []


v13 p11 p12 =
    let
        l14 =
            case (B (String.fromInt 80)) of
                A n15 ->
                    (not (not True))

                B s16 -
      >
                    ((List.length p11) == v1)

                C ->
                    False
    in
    False


v17 : Maybe String
v17 =
    (Just ("s86" ++ "s74"))
