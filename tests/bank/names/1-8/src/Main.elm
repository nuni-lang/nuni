-- expect: reject names
-- expect-region: 31:28-31:34
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a3 + a1 + A.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + Bee.common + a3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a4 + A.a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a4 + a3 + A.nope) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + a1 + A.a4 + (m2 1)) x11
