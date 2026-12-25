-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,app:A.a3,app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m1 = app:A.T1,app:A.common,app:B.b5,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:A.a3,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B exposing (b5)


m0 x1 =
    (\y2 -> y2 + B.b4 + A.a3 + a1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            b5 + (m0 1) + A.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + B.b1) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + (m1 1) + A.a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
