-- expect: reject types
-- expect-region: 45:33-45:34
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    case (B "s90") of
        A n3 ->
            case C of
                A n5 ->
                    ("s67" ++ (String.fromInt 53))

                B s6 ->
                    "s72"

                C ->
                    ({ a = 42, b = "s87" }).b

        B s4 ->
            "s47"

        C ->
            ({ a = 87, b = "s37" }).b


v8 : R -> Bool
v8 p7 =
    False


v10 : R -> U
v10 p9 =
    case C of
        A n11 ->
            case (Just ("s8" ++ 1)) of
                Just x13 ->
                    C

                Nothing ->
                    (A n11)

        B s12 ->
            (A 37)

        C ->
            (A (String.length "s55"))


v14 =
    C


v17 p15 p16 =
    C
