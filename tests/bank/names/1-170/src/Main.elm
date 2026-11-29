-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a3, a4, T(..))
import B exposing (b2)
import Missing


m0 x1 =
    (\y2 -> y2 + A.a3) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.b1) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1 + A.a4
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            a4 + A.a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + B.common + B.b2) x9
