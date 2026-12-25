-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a3,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.T1,app:A.common ;
-- expect-resolved: m2 = app:A.a2,app:A.a5,app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:Main.m0,app:Main.m1,app:Main.m2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m4 = app:A.T1,app:A.a5 ;
module Main exposing (..)

import A exposing (a5, T(..))
import B exposing (b4)


m0 x1 =
    let
        y2 =
            A.a3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.common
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
            B.b1 + a5 + A.a2
    in
    y6 + x5


m3 x7 =
       (\y8 -> y8 + (m1 1) + (m0 1) + (m2 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a5
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
