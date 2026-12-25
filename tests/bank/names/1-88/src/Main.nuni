-- expect: reject names
-- expect-region: 13:23-13:25
module Main exposing (..)

import A exposing (a1, a2, a4, T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a4 + Bee.b1) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a4 + zz) x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + Bee.common + A.a3) x5


m3 x7 =
    let
        y8 =
            Bee.b3 + A.a4 + Bee.b3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
