-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a2,app:A.a3,app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.T1,app:Main.m0 ;
-- expect-resolved: m2 = app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:A.T1,app:B.b4 ;
-- expect-resolved: m4 = app:B.b3,app:B.b5,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m5 = app:B.b4,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a2, a4, T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            A.a2 + A.a3 + a4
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
            (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            b3 + B.b5
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + B.common + B.b4) x11
