-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee
import Missing


m0 x1 =
    (\y2 -> y2 + a1 + a1) x1


m1 x3 =
    let
        y4 =
            (m0 1) + Bee.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a2
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.common + Bee.b1 + Bee.common) x7
