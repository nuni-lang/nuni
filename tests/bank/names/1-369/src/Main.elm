-- expect: reject names
-- expect-region: 3:35-3:42
module Main exposing (..)

import A exposing (a2, a4, T(..), nothere)
import B exposing (b1)


m0 x1 =
    (\y2 -> y2 + B.b1 + A.common + A.a4) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.common + (m0 1) + b1) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.common) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a2 + A.a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m1 1) + (m0 1) + (m0 1)
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m2 1) + A.a4
    in
    y12 + x11
