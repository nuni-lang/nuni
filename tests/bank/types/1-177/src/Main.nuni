-- expect: reject types
-- expect-region: 18:31-18:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : String
v1 =
    (({ a = 15, b = ("s18" ++ 1) }).b ++ ({ a = 98, b = "s46" }).b)


v2 : Int
v2 =
    let
        l3 =
            (B v1)
    in
    case (B "s35") of
        A n4 ->
            case (B (String.fromInt 70)) of
                A n6 ->
                    (String.length (String.fromInt n4))

                B s7 ->
                    n4

                C ->
                    48

        B s5 ->
            (({ a = 63, b = s5 }).a + 47)

        C ->
            ((List.length []) + 21)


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
                    (v2 == (36 + v2))

                C ->
                    False
    in
    False


v15 : Maybe String
v15 =
    (Just ("s74" ++ "s86"))


v16 =
    (B (v1 ++ "s36"))
