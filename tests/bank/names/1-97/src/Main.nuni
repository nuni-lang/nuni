-- expect: reject names
-- expect-region: 31:23-31:25
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.common + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a1 + zz) x5
