-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b1,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:B.b2,app:B.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a5, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b1 + Bee.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.common + (m0 1) + Bee.b2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    y6 + x5
