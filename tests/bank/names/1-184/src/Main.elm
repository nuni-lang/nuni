-- expect: reject names
-- expect-region: 12:27-12:33
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a3 + A.a1) x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.nope) x3


m2 x5 =
    let
        y6 =
            A.common + A.a5 + a3
    in
    y6 + x5
