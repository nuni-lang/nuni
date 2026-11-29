-- expect: reject names
-- expect-region: 12:6-12:10
module Main exposing (..)

import A exposing (a1, a2, a3, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.common) x1


m1 : Nope -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            a3 + Bee.b1
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + (m2 1) + A.a3 + (m0 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m3 1) + a3
    in
    y10 + x9


m5 x11 =
    (\y12 -> y12 + Bee.b4 + A.common + (m3 1)) x11
