-- expect: reject names
-- expect-region: 14:9-14:11
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a3 + B.common + A.a3) x1


m1 x3 =
    let
        x3 =
            (m0 1) + B.b1 + (m0 1)
    in
    x3 + x3


m2 x5 =
    let
        y6 =
            (m0 1) + (m1 1) + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            a3 + A.a3 + (m2 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a1 + a3) x9
