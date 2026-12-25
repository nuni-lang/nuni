-- expect: reject names
-- expect-region: 22:27-22:33
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a3 + a5 + A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a1 + (m0 1) + B.b1) x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + common) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
