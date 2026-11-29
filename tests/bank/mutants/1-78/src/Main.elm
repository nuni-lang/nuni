-- expect: reject syntax
module Main exposing (..)

import exposing A (a1, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a1 + B.b2 + A.a2) x1


m1 x3 =
    (\y4 -> y4 + a1 + A.a2) x3


m2 x5 =
    let
        y6 =
            B.common + (m0 1)
    in
    y6 + x5
