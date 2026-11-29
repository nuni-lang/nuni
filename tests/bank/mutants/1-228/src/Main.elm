-- expect: reject names
-- expect-region: 25:5-25:7
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a3 + Bee.b2 + Bee.b1
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.a3 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + a3
    in
    Y6 + x5
