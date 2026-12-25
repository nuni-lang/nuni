-- expect: reject patterns
-- expect-region: 55:13-60:25
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    (Just ({ a = 36, b = "s1" }).b)


v2 : U
v2 =
    case (A (24 + 35)) of
        A n3 ->
            case (A ({ a = 11, b = "s70" }).a) of
                A n5 ->
                    (B (String.fromInt 5))

                B s6 ->
                    C

                C ->
                    (B "s19")

        B s4 ->
            (A (List.length []))

        C ->
            (B ("s81" ++ "s58"))


v8 : Maybe String -> U
v8 p7 =
    v2


v9 : List Int
v9 =
    []


v12 p10 p11 =
    let
        l13 =
            case (B (String.fromInt 61)) of
                B s15 ->
                    ((79 + 53) == (41 + 36))

                C ->
                    True
    in
    ((p11).a < (List.length []))


v17 : Bool -> R
v17 p16 =
    { a = (31 + 35), b = (String.fromInt 27) }
