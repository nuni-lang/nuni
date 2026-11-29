-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,app:A.common,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.a2,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:B.b1,app:B.b2,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a2, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + a2 + a2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + a2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.b1 + Bee.b2 + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
