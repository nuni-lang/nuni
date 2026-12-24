-- expect: reject names
-- expect-region: 19:6-19:10
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    (\y2 -> y2 + B.b4) x1


m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    y4 + x3


m2 : Nope -> Int
m2 x5 =
    let
        y6 =
            b1 + a1 + b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + A.a3) x7


m4 x9 =
    (\y10 -> y10 + B.b4 + (m3 1) + B.b3) x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + (m0 1) + a3) x11
