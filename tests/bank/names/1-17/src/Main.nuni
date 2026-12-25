-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a1,app:B.b2,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.a3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.T1,app:B.b2 ;
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3 + A.a1 + Bee.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + A.a3 + a3 + (m0 1)) x3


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
