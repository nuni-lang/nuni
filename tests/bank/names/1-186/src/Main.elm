-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.T1,app:B.b1 ;
-- expect-resolved: m2 = app:A.a1,app:A.a3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m3 = app:A.a3,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.a1,app:Main.m3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a1 + a2) x1


m1 x3 =
    let
        y4 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + A.a3 + (m0 1) + A.a1) x5


m3 x7 =
    (\y8 -> y8 + a3 + Bee.common) x7


m4 x9 =
    (\y10 -> y10 + (m3 1) + A.a1) x9
