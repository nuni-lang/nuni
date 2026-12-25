-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a4,app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:B.b2,app:B.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.a5,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a1, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a4 + Bee.b1 + Bee.b1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            Bee.b2 + Bee.common + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + (m0 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + A.a5) x7
