-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b3)
import Missing


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + B.b4 + A.a1 + B.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a4 + A.common + a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m0 1) + (m1 1) + B.b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m2 1) + b3) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + (m1 1) + (m2 1) + B.common) x9
