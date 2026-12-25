-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a2 ;
-- expect-resolved: m1 = app:A.a2,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.a1,app:B.b1,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.a2) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b1 + A.a1 + Bee.b3
    in
    y6 + x5
