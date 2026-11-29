-- expect: reject names
-- expect-region: 35:41-35:43
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a1 + a1 + a2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a2 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + Bee.b1) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a2 + A.a1 + Bee.b3 + zz) x7
