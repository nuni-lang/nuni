-- expect: reject names
-- expect-region: 22:27-22:29
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + a4 + B.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3 + a4 + A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1) + A2) x5


m3 x7 =
    (\y8 -> y8 + A.a1) x7
