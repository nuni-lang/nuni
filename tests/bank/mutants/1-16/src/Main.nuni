-- expect: reject syntax
-- expect-region: 12:5-12:8
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a4) x1


m1 = x3
    let
        y4 =
            A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + Bee.b2 + A.a1 + a4) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a3 + Bee.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
