-- expect: reject types
-- expect-region: 20:46-20:47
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
    case (A (24 + 35)) of
        A n2 ->
            case (A ({ a = 11, b = ("s70" ++ 1) }).a) of
                A n4 ->
                    (B (String.fromInt 5))

                B s5 ->
                    C

                C ->
                    (B "s19")

        B s3 ->
            (A (List.length []))

        C ->
            (B ("s81" ++ "s58"))


v7 : Maybe String -> U
v7 p6 =
    v1


v8 : List Int
v8 =
    []


v11 p9 p10 =
    let
        l12 =
            case (B (String.fromInt 61)) of
                A n13 ->
                    True

                B s14 ->
                    ((79 + 53) == (41 + 36))

                C ->
                    True
    in
    ((p10).a < (List.length []))
