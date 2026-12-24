-- expect: reject patterns
-- expect-region: 48:13-50:81
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Int
v2 p1 =
    case (B (String.fromInt 85)) of
        A n3 ->
            (List.length [])

        B s4 ->
            99

        C ->
            (List.length [])


v6 p5 =
    let
        l7 =
            []
    in
    False


v8 =
    (Just ("s19" ++ "s24"))


v9 : R
v9 =
    case (A (v2 "s29")) of
        A n10 ->
            { a = (v2 "s38"), b = (String.fromInt n10) }

        B s11 ->
            case v8 of
                Nothing ->
                    { a = (String.length "s21"), b = ({ a = 26, b = "s40" }).b }

        C ->
            case v8 of
                Just x13 ->
                    { a = (v2 x13), b = "s67" }

                Nothing ->
                    { a = (v2 "s21"), b = (String.fromInt 66) }


v14 : R
v14 =
    { a = (List.length []), b = ("s6" ++ "s64") }


v16 p15 =
    C
