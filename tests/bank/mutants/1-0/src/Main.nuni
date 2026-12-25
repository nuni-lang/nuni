-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a4, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + Bee.b3 + A.common
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + Bee.b2) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a2 + Bee.b1 + Bee.b4
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            (m2 1) + A.a3 + (m1 1)
    in
    case T1 of
        T1 ->
            y8

        T2 - ->
            x7
