-- expect: reject types
-- expect-region: 23:17-23:20
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a2 + A.a1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 [1]) + a3 + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
