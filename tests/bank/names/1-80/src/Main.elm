-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:B.b1 ;
-- expect-resolved: m1 = app:A.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.common,app:B.b3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m4 = app:A.T1,app:A.a5,app:B.b3,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a3, a4, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + A.common) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.a4) x5


m3 x7 =
    (\y8 -> y8 + (m0 1) + Bee.b3 + A.common) x7


m4 x9 =
    let
        y10 =
            A.a5 + Bee.b3 + Bee.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
