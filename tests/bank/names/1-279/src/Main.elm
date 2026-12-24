-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:B.b1,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.a4,app:B.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a3, a4, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a3
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + a4) x3


m2 x5 =
    let
        y6 =
            (m0 1) + B.b1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            B.common + a4 + (m0 1)
    in
    y8 + x7
