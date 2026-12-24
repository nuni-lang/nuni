-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a4,app:B.b1,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.T1,app:B.b4 ;
-- expect-resolved: m3 = app:A.a4,app:B.b5,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m4 = app:B.b4,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b1 + A.a4 + Bee.b2
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a4 + Bee.b5
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + Bee.common + Bee.b4) x9
