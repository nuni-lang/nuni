-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a1,app:B.b5,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m3 = app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m4 = app:A.T1,app:A.common ;
module Main exposing (..)

import A exposing (a1, a2, a3, T(..))
import B exposing (b5)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a1) x1


m1 x3 =
    let
        y4 =
            A.common + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b5 + (m1 1) + A.a1) x5


m3 x7 =
    let
        y8 =
            (m2 1)
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            A.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
