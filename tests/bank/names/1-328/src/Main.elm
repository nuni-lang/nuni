-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b1)
import Missing


m0 x1 =
    (\y2 -> y2 + A.common + A.a1 + a3) x1


m1 x3 =
    let
        y4 =
            (m0 1) + B.b3 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b4 + B.common + B.b4) x5


m3 x7 =
    let
        y8 =
            (m0 1) + (m2 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + B.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
