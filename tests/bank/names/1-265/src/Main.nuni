-- expect: reject names
-- expect-region: 26:9-26:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a1 + Bee.common + A.a4
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.a5 + A.a2 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        x5 =
            (m1 1) + (m0 1)
    in
    x5 + x5


m3 x7 =
    (\y8 -> y8 + a3) x7
