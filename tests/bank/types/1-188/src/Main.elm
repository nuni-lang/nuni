-- expect: reject types
-- expect-region: 43:12-43:15
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> Bool
v2 p1 =
    (not True)


v5 p3 p4 =
    let
        l6 =
            (B p3)
    in
    (B (String.fromInt 73))


v9 p7 p8 =
    case C of
        A n10 ->
            True

        B s11 ->
            False

        C ->
            (not (False && False))


v13 : String -> List Int
v13 p12 =
    ([] ++ "x")


v14 =
    (Just ("s19" ++ "s24"))
