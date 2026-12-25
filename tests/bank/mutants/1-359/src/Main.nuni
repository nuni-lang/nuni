-- expect: reject types
-- expect-region: 30:29-30:32
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a4 + a1 + Bee.common
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.a4 + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + Bee.b2 + Bee.b3 + a5) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a2 + (m2 [1]) + a2) x7
