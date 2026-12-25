-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b5,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:B.b3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a2,app:A.a3,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m3 = app:B.b1,app:B.b4,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m4 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m5 = app:A.T1,app:B.b3,app:B.b5,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b5
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b3 + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + a2 + B.b3 + A.a3) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + B.b4 + (m2 1) + b1) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a2) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            B.b3 + B.b5
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
