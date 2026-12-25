-- expect: reject names
-- expect-region: 39:44-39:46
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a2 + a1) x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1)) x3


m2 x5 =
    let
        y6 =
            (m1 1) + Bee.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a1
    in
    y8 + x7


m4 x9_ =
    (\y10 -> y10 + A.a2 + Bee.b4 + Bee.b4) x9
