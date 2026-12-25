-- expect: reject names
-- expect-region: 18:27-18:35
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a1) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.b4 + A.a3) x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + A.hidden) x5
