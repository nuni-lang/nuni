-- expect: reject types
-- expect-region: 18:10-18:13
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> Maybe String -> Int
v3 p1 p2 =
    (8 + "x")


v6 p4 p5 =
    case (B ({ p5 | a = 40 }).b) of
        A n7 ->
            case (Just "s18") of
                Just x9 ->
                    (x9 ++ "s67")

                Nothing ->
                    (String.fromInt n7)

        B s8 ->
            s8

        C ->
            (String.fromInt (String.length "s6"))


v10 =
    True
