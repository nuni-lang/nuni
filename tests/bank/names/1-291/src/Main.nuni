-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b2,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a1,app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.common,app:B.b1,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m3 = app:A.a1,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.T1,app:A.a2,app:B.b1,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m5 = app:A.a4,app:A.common,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b2 + Bee.b3
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + a4 + a1) x3


m2 x5 =
    (\y6 -> y6 + Bee.b1 + (m1 1) + A.common) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m2 1) + a1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b1 + (m0 1) + a2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.common + a4
    in
    y12 + x11
