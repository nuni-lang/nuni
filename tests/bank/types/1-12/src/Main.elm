-- expect: reject types
-- expect-region: 33:48-33:49
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> String -> U
v3 p1 p2 =
    C


v5 p4 =
    (93 + ({ a = 80, b = "s53" }).a)


v8 p6 p7 =
    let
        l9 =
            case (v3 (A 37) p7) of
                A n10 ->
                    p6

                B s11 ->
                    [ ({ a = 18, b = ("s51" ++ 1) }).a, ({ a = 93, b = s11 }).a ]

                C ->
                    []
    in
    let
        l12 =
            (97 < 34)
    in
    case (A 80) of
        A n13 ->
            if l12 then
                (Just ({ a = n13, b = p7 }).b)

            else
                (Just (p7 ++ p7))

        B s14 ->
            case (Just s14) of
                Just x15 ->
                    Nothing

                Nothing ->
                    (Just ("s50" ++ p7))

        C ->
            if l12 then
                (Just ({ a = 92, b = "s37" }).b)

            else
                (Just p7)


v17 p16 =
    (String.fromInt (List.length []))


v20 : R -> Maybe String -> Maybe String
v20 p18 p19 =
    (Just "s84")


v21 =
    case Nothing of
        Just x22 ->
            "s13"

        Nothing ->
            case (v3 C "s51") of
                A n23 ->
                    "s94"

                B s24 ->
                    ({ a = 57, b = s24 }).b

                C ->
                    ((String.fromInt 10) ++ (String.fromInt 73))


v25 : U
v25 =
    if (({ a = 9, b = "s57" }).a < 53) then
        (A (v5 False))

    else
        C
