-- expect: reject patterns
-- expect-region: 20:9-20:11
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.common + A.a2) x1


m1 x3 =
    let
        y4 =
            A.a3
    in
    case T1 of
        T1 ->
            y4

        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + Bee.b2) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m2 1)) x7
