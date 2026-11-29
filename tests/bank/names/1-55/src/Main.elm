-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a1,app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:A.a3,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a2 + A.a1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1) + a3 + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
