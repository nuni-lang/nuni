-- expect: reject names
-- expect-region: 17:6-17:10
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + B.b3) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.common + A.common) x3


m2 : Nope -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1)) x5
