-- expect: reject names
-- expect-region: 8:30-8:32
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 x1 =
    (\y2 -> y2 + a3 + B.b2 + zz) x1


m1 x3 =
    let
        y4 =
            A.a1
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a2 + B.b3) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a1 + A.common) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            B.b4 + B.b2 + B.b4
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
