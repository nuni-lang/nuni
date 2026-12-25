-- expect: reject syntax
-- expect-region: 35:9-35:11
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2 + A.a2 + B.b3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + b3 + (m0 1) + A.a1) x3


m2 x5 =
    (\y6 -> y6 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a1
    in
    case T1 of
           T1 ->
            y8

        T2 ->
            x7
