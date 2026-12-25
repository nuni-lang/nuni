-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b2,app:B.b3,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.a1,app:A.a5,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a5,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:A.T1,app:B.b3,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a1, a5, T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            B.b2 + b3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1 + A.a5
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b2 + a5) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + b3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
