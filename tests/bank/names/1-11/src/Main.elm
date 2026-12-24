-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:Main.m0 ;
-- expect-resolved: m2 = app:A.T1,app:A.a2 ;
-- expect-resolved: m3 = app:B.b1,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m4 = app:A.T1,app:A.common ;
-- expect-resolved: m5 = app:A.T1,app:A.a1,app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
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


m3 x7 =
    (\y8 -> y8 + b1 + B.b1 + (m2 1)) x7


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


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.a1 + A.a4
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
