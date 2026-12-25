-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a4,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.a3,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m4 = app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.common
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + B.b3 + A.a4) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            b2 + A.a3 + B.b2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a4) x9
