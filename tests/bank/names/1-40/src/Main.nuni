-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a5,app:B.b3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.T1,app:B.b2 ;
-- expect-resolved: m3 = app:A.T1,app:A.a1 ;
module Main exposing (..)

import A exposing (a1, a2, a3, a5, T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b3 + (m0 1) + A.a5
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.b2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
