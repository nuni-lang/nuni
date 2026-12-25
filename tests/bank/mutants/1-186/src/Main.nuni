-- expect: reject patterns
-- expect-region: 17:5-19:15
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a1 + a2) x1


m1 x3 =
    let
        y4 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y4


m2 x5 =
    (\y6 -> y6 + A.a3 + (m0 1) + A.a1) x5


m3 x7 =
    (\y8 -> y8 + a3 + Bee.common) x7


m4 x9 =
    (\y10 -> y10 + (m3 1) + A.a1) x9
