-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.T1,app:A.a2,app:A.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m4 = app:B.common,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + A.a3 + A.a3) x3


m2 x5 =
    let
        y6 =
            A.common + A.a2 + A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            Bee.b1
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + (m2 1) + Bee.common
    in
    y10 + x9
