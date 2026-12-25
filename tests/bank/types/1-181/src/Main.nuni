-- expect: reject types
-- expect-region: 20:35-20:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    let
        l2 =
            case (Just (("s46" ++ 1) ++ "s22")) of
                Just x3 ->
                    Nothing

                Nothing ->
                    (Just ({ a = 14, b = "s36" }).b)
    in
    case (A (String.length "s17")) of
        A n4 ->
            case l2 of
                Just x6 ->
                    C

                Nothing ->
                    (A (String.length "s63"))

        B s5 ->
            if (not (False && True)) then
                (B "s65")

            else
                C

        C ->
            C


v7 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x8 ->
            case C of
                A n9 ->
                    ((String.length "s21") + 97)

                B s10 ->
                    87

                C ->
                    (String.length ({ a = 92, b = "s70" }).b)

        Nothing ->
            (String.length (String.fromInt 61))


v13 p11 p12 =
    if (not True) then
        let
            l14 =
                C
        in
        { a = v7, b = "s42" }

    else
        { a = (String.length "s86"), b = "s36" }
