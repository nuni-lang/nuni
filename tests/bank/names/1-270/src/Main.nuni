-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.T1,app:B.b2 ;
-- expect-resolved: m1 = app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:A.a3,app:B.b2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m3 = app:A.a2,app:A.a3,app:B.b1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m4 = app:A.T1,app:A.common ;
module Main exposing (..)

import A exposing (a2, a4, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.common
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + B.b2 + A.a3) x5


m3 x7 =
    (\y8 -> y8 + B.b1 + A.a3 + a2) x7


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
