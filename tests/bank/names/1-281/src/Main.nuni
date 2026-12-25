-- expect: reject names
-- expect-region: 10:9-10:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        x1 =
            Bee.b2
    in
    x1 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + Bee.b2) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1)) x5


m3 x7 =
    (\y8 -> y8 + Bee.b5) x7
