-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b2,app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.a1,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:B.common,app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b4 + B.b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.common + (m1 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
