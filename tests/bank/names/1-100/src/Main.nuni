-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.a1,app:A.a5,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.T1,app:A.a2 ;
-- expect-resolved: m3 = app:B.b1,app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.a1,app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a3, a4, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.a5 + A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b1 + (m1 1) + (m0 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a4 + A.a1) x9
