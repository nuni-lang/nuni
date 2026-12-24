-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b1)
import Missing


m0 x1 =
    let
        y2 =
            a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + B.b4 + B.b3) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a1) x7
