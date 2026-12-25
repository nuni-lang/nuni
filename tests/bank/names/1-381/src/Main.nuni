-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:B.b2,app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:B.b4,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a3,app:A.common,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m3 = app:A.a4,app:B.b2,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m4 = app:A.T1,app:B.b5,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b4 + Bee.b4 + Bee.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            Bee.b4 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a3 + A.common
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.b2 + a4 + (m0 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b5 + Bee.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
