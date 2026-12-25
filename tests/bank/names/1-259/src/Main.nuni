-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:B.b5 ;
-- expect-resolved: m1 = app:B.b1,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m2 = app:A.a4,app:B.b2,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b5)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + B.b1 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + B.b2 + A.a4
    in
    y6 + x5
