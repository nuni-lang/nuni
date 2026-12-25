-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b3)
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a3
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + (m0 1)) x5


m3 x7 =
    let
        y8 =
            A.a2 + (m2 1) + B.b1
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a3 + a1) x9
