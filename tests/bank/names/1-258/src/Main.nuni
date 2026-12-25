-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b1)
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b1 + (m1 1) + A.a1
    in
    y8 + x7
