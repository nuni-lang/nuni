-- expect: reject types
-- expect-region: 27:37-27:38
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
    case p2 of
        Just x4 ->
            Nothing

        Nothing ->
            case p1 of
                Just x5 ->
                    p2

                Nothing ->
                    (Just ("s95" ++ 1))


v8 : Int -> U -> Int
v8 p6 p7 =
    let
        l9 =
            (B (String.fromInt 37))
    in
    p6


v11 p10 =
    (String.fromInt (List.length []))


v14 : R -> Maybe String -> Maybe String
v14 p12 p13 =
    (Just "s84")


v15 =
    case Nothing of
        Just x16 ->
            "s13"

        Nothing ->
            case (A (v8 51 C)) of
                A n17 ->
                    "s94"

                B s18 ->
                    ({ a = 57, b = s18 }).b

                C ->
                    ((String.fromInt 10) ++ (String.fromInt 73))


v19 : U
v19 =
    if (({ a = 9, b = "s57" }).a < 53) then
        (B (v11 49))

    else
        C


v22 p20 p21 =
    case C of
        A n23 ->
            True

        B s24 ->
            False

        C ->
            (not True)
