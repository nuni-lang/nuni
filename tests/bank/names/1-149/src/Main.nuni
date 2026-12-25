-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:A.a1,app:A.a2,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.common,app:B.b3,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.a1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.T1,app:Main.m0 ;
-- expect-resolved: m4 = app:A.T1,app:A.a1,app:B.b2,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m5 = app:A.T1,app:A.a2,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2 + Bee.common + A.a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.common + Bee.b3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m0 1) + Bee.b2 + a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m1 1) + A.a2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
