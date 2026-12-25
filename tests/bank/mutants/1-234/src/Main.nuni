-- expect: reject types
-- expect-region: 9:39-9:43
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b2 + Bee.common) [x1]


m1 x3 =
    let
        y4 =
            a1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
