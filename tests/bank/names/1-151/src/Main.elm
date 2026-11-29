-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:B.b4,app:B.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            B.b4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            b3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b4 + (m0 1) + B.common) x5
