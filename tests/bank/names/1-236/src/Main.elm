-- expect: reject names
-- expect-region: 16:34-16:42
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    let
        y2 =
            A.a2 + A.a3
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.a4 + A.hidden) x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + a3) x5


m3 x7 =
    let
        y8 =
            A.a2
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            b2 + (m2 1) + B.b1
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + (m0 1) + a4 + B.b1) x11
