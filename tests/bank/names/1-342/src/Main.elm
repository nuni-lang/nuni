-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m5 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,app:B.b2,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.common,app:B.b4,app:B.b5,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.T1,app:B.b4,app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m4 = app:B.b1,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m5 = app:A.T1,app:A.a1,app:B.b4,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b2 + A.a2 + B.common
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b5 + B.b4 + A.common
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1) + B.b4 + (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            B.b3
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            (m1 1) + B.b1
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            a1 + B.b4 + (m2 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
