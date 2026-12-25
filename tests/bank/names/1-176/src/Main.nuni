-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,app:A.a3,app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m1 = app:A.a1,app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:A.common,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a3 + Bee.b1 + A.a2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1 + A.a3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.common + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + a3 + A.a3) x7
