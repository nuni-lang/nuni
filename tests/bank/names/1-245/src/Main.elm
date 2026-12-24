-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a5,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a1,app:A.a3,app:A.a5,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.T1,app:A.a4,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:A.common,app:Main.m0,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a5 + A.a5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a3 + A.a5 + A.a1) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + A.a4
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
            A.common + (m2 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
