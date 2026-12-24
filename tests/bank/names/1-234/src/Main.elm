-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b2,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.a1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:A.common ;
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b2 + Bee.common) x1


m1 x3 =
    let
        y4 =
            a1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
