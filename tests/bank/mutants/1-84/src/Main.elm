-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a1) x1


m1 x3 =
    (\y4 >- y4 + Bee.b1 + Bee.b4) x3


m2 x5 =
    let
        y6 =
            A.a1 + (m0 1)
    in
    y6 + x5
