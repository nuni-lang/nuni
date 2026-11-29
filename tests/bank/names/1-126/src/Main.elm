-- expect: reject names
-- expect-region: 10:9-10:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        x1 =
            Bee.b3 + a1
    in
    x1 + x1


m1 x3 =
    (\y4 -> y4 + A.a2 + Bee.common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a1 + Bee.b2 + A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
