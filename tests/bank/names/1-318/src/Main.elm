-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a3,app:B.b1,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m1 = app:A.a3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.a4,app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a2, a3, a4, a5, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b2 + Bee.b1 + A.a3) x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + a3) x3


m2 x5 =
    let
        y6 =
            A.a4 + Bee.b1
    in
    y6 + x5
