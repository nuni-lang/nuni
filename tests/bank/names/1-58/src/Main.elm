-- expect: reject names
-- expect-region: 8:30-8:36
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    (\y2 -> y2 + a4 + A.a5 + common) x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + a4) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1) + (m0 1) + a2) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + A.a2) x9


m5 x11 =
    (\y12 -> y12 + a2) x11
