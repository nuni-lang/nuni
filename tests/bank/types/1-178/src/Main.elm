-- expect: reject types
-- expect-region: 26:16-26:19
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
    case (Just ({ a = 40, b = "s90" }).b) of
        Just x2 ->
            if (not (1 == 73)) then
                C

            else
                C

        Nothing ->
            (A "x")


v5 p3 p4 =
    let
        l6 =
            v1
    in
    (A (String.length "s49"))


v7 =
    let
        l8 =
            (v5 ("s16" ++ "s68") Nothing)
    in
    let
        l9 =
            if (not (95 == 37)) then
                (Just (String.fromInt 38))

            else
                (Just "s39")
    in
    case C of
        A n10 ->
            (v5 "s38" Nothing)

        B s11 ->
            case (A (String.length s11)) of
                A n12 ->
                    (v5 (String.fromInt n12) l9)

                B s13 ->
                    (A (34 + 8))

                C ->
                    (A (String.length "s21"))

        C ->
            if ((String.length "s40") == ({ a = 67, b = "s18" }).a) then
                (v5 "s36" Nothing)

            else
                (B "s21")


v15 : Bool -> U
v15 p14 =
    (A (List.length []))
