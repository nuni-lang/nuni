-- expect: accept
-- expect-type: v3 : t0 -> t1 -> t1
-- expect-type: v5 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v6 : elm/core:Maybe.Maybe t0
-- expect-resolved: v3 = ;
-- expect-resolved: v5 = elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = app:Main.v3,app:Main.v5 ;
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
    p2


v5 p4 =
    Nothing


v6 =
    (v3 { a = 80, b = "s97" } (v5 21))
