-- expect: reject types
-- expect-region: 29:17-29:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    C


v3 p2 =
    p2


v6 p4 p5 =
    let
        l7 =
            (List.length [ 59, 23 ])
    in
    { a = (39 + "x"), b = p4 }
