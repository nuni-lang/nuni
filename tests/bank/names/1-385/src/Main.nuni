-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, a2, a5, T(..))
import B exposing (b1)
import Missing


m0 x1 =
    (\y2 -> y2 + A.common) x1


m1 x3 =
    let
        y4 =
            A.common + (m0 1) + A.a5
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    y6 + x5
