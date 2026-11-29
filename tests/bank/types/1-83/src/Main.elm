-- expect: reject types
-- expect-region: 30:31-30:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    (List.map (\e4 -> e4) (29 :: []))


v5 : Bool
v5 =
    let
        l6 =
            let
                l7 =
                    ({ a = 28, b = "s56" }).a
            in
            "s42"
    in
    ((not False) && (False && 1))


v8 : Bool
v8 =
    ((List.length []) < 32)


v10 p9 =
    { a = (List.length []), b = ({ a = 31, b = "s73" }).b }
