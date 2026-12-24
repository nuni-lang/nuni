-- expect: reject names
-- expect-region: 12:4-12:6
module Main exposing (..)

import A exposing (a1, a2, a3, a4, T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + a3) x1


m1 : Int -> Int
m1 X3 =
    (\y4 -> y4 + a4) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1) + a4) x5
