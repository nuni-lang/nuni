-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b3)
import Missing


m0 x1 =
    let
        y2 =
            B.b2 + B.common + A.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + b3) x5


m3 x7 =
    let
        y8 =
            (m2 1) + A.a2
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            B.b3 + b3 + (m3 1)
    in
    y10 + x9
