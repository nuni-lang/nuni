-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.T1,app:B.b3 ;
-- expect-resolved: m2 = app:A.T1,app:Main.m0 ;
-- expect-resolved: m3 = app:A.a2,app:B.b1,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.T1,app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m5 = app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a1 + A.a1 + A.a2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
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
            A.a2 + (m2 1) + B.b1
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            a2 + A.a2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + B.b4) x11
