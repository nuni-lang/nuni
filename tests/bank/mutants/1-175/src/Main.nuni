-- expect: reject names
-- expect-region: 11:1-11:3
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + A.a1 + B.b1) x1


m0 x1 =
    (\y2 -> y2 + A.a1 + B.b1) x1


m1 x3 =
    let
        y4 =
            B.b1
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + B.b1 + A.a2) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a2 + a2) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            B.b1 + B.b2 + b2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
