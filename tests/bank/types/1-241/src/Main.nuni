-- expect: reject types
-- expect-region: 18:18-18:19
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> U
v2 p1 =
    (B ("s21" ++ 1))


v3 : List Int
v3 =
    []


v6 p4 p5 =
    let
        l7 =
            case (B (String.fromInt 80)) of
                A n8 ->
                    (not (not True))

                B s9 ->
                    ((String.length "s44") == (59 + 78))

                C ->
                    False
    in
    False


v10 : Maybe String
v10 =
    (Just (String.fromInt 77))


v11 : List Int
v11 =
    v3


v13 : R -> Int
v13 p12 =
    59
