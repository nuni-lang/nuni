-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a4,app:A.a5,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.T1,app:A.a1,app:A.a3,app:A.a4,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a5 + A.a4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a1) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1 + a3 + a4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
