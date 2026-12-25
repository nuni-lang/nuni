-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a3,app:B.b4,app:Main.m0,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b1)


m0 x1 =
    let
        y2 =
            a1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a3 + (m0 1) + B.b4
    in
    y6 + x5
