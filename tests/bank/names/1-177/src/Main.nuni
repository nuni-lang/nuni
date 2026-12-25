-- expect: reject names
-- expect-region: 24:40-24:46
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            B.common + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.common + A.common + a3 + common
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b2 + a2) x5


m3 x7 =
    let
        y8 =
            (m1 1) + b4 + (m2 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + a2 + a4) x9
