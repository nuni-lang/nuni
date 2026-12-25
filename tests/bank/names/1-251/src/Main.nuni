-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.T1,app:B.b2,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:A.a3,app:Main.m0,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:B.b1,app:B.b3,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m5 = app:A.a2,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.common + B.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a2 + a2) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + B.b2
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
            a3 + (m2 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + B.b3 + b1 + (m2 1)) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            a2 + (m1 1)
    in
    y12 + x11
