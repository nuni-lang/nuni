-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a3,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.a1 ;
-- expect-resolved: m2 = app:A.a2,app:B.b3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + A.a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a2 + Bee.b3 + (m0 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.b3) x7
