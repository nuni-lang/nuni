-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a3,app:A.a4,app:A.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.T1,app:A.a5,app:B.b3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.T1,app:B.b3,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.a1,app:A.a3,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m4 = app:A.a4,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m5 = app:A.a3,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a4 + a3 + A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a5 + Bee.b3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + Bee.b3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + a1 + (m1 1) + A.a3) x7


m4 x9 =
    (\y10 -> y10 + Bee.b2 + a4) x9


m5 x11 =
    (\y12 -> y12 + (m2 1) + a3) x11
