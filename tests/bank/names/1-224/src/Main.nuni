-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:B.b1,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a3 + A.a2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b1 + (m0 1) + Bee.b1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    y6 + x5
