-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:B.b4,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.T1,app:A.a4,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + a2) x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + Bee.b4 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a4 + (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
