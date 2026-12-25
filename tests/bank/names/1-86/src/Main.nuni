-- expect: reject names
-- expect-region: 21:43-21:49
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + B.b1 + common) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a1) x5


m3 x7 =
    (\y8 -> y8 + (m0 1) + a1 + B.b1) x7


m4 x9 =
    let
        y10 =
            B.common + A.common + a2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
