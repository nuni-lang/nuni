-- expect: reject names
-- expect-region: 22:1-22:3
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
    ("s91" ++ "s23")


v1 : String
v1 =
    ("s91" ++ "s23")


v3 : R -> R
v3 p2 =
    let
        l4 =
            { p2 | a = (87 + 37) }
    in
    { p2 | a = 53 }


v6 : R -> U
v6 p5 =
    case C of
        A n7 ->
            case (Just v1) of
                Just x9 ->
                    C

                Nothing ->
                    C

        B s8 ->
            let
                l10 =
                    C
            in
            case (Just "s99") of
                Just x11 ->
                    l10

                Nothing ->
                    l10

        C ->
            (B "s40")


v12 =
    C


v13 =
    [ (List.length []), (List.length []) ]
