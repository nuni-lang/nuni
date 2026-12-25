-- expect: reject names
-- expect-region: 10:46-10:48
module Main exposing (..)

import A exposing (a3, a4, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a2 + Bee.common + Bee.common + zz
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a1 + Bee.b1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.a1 + (m1 1) + a4) x5
