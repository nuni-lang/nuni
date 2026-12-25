-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a3 ;
-- expect-resolved: m1 = app:A.T1,app:A.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:B.b1,app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m3 = app:A.T1,app:Main.m0,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.a4,app:B.b2,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m5 = app:A.T1,app:B.b1,app:B.b2,app:Main.m3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.common + (m0 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + Bee.b1 + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + (m0 1) + (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + A.a4 + (m2 1) + Bee.b2) x9


m5 x11 =
    let
        y12 =
            Bee.b2 + (m3 1) + Bee.b1
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
