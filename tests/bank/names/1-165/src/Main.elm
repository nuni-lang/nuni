-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:B.b1,app:B.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + b1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            B.b1 + (m0 1) + B.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
