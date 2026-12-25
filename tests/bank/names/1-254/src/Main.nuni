-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a3,app:B.b1,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.a3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.a3,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a3 + Bee.b2 + Bee.b1
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.a3 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + a3
    in
    y6 + x5
