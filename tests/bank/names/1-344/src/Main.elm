-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.common ;
-- expect-resolved: m1 = app:A.a1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:A.a2,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a1, a3, a5, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + A.a1) x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + A.a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
