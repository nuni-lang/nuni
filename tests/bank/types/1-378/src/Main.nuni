-- expect: reject types
-- expect-region: 31:52-31:55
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
    let
        l3 =
            ({ p1 | a = 89 }).b
    in
    let
        l4 =
            case (A 84) of
                A n5 ->
                    p1

                B s6 ->
                    { p1 | a = (List.length []) }

                C ->
                    { p1 | a = (List.length ([] ++ "x")) }
    in
    (A 45)


v9 p7 p8 =
    if (({ a = 39, b = "s90" }).a < (64 + 77)) then
        ((String.length "s20") == 64)

    else
        True


v12 p10 p11 =
    p11
