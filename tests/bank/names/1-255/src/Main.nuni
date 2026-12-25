-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a5,app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.T1,app:A.a1,app:A.a5,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.a5,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a5, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + B.b4 + a5) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1 + A.a5 + B.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + a5 + A.a5
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m0 1)) x7
