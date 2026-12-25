-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,app:A.a2,app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m1 = app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:A.a2,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.a2,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
module Main exposing (..)

import A exposing (a1, a2, a3, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a4 + A.a1 + a2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + (m1 1) + a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + a2 + a2 + (m2 1)) x9
