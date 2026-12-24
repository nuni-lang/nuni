-- expect: reject syntax
-- expect-region: 8:7-8:10
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 let
    =
        y2 =
            a1 + A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + Bee.common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.common
    in
    y6 + x5
