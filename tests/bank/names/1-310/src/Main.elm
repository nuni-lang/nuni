-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:B.b4,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:A.common ;
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b4 + Bee.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
