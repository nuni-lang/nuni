-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.a2 ;
-- expect-resolved: m2 = app:A.T1,app:A.a2,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.a2,app:B.common,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.T1,app:A.a1,app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m5 = app:A.a2,app:B.b5,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b2 + A.a1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a2 + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            a2 + (m0 {- c -} 1) + Bee.common
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            Bee.b4 + A.a1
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
            a2 + Bee.b5
    in
    y12 + x11
