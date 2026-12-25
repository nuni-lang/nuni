-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,app:A.a2,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m1 = app:A.T1,app:B.b2,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:B.b2,app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:A.common,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a1 + Bee.b3 + A.a2) x1


m1 x3 =
    let
        y4 =
            Bee.common + Bee.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b2 + (m0 1) + (m1 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            (m2 1) + A.common
    in
    y8 + x7
