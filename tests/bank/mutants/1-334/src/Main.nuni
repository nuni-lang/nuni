-- expect: reject patterns
-- expect-region: 20:9-20:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b1 + A.common) x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a4 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a2 + A.a3 + Bee.b3) x5
