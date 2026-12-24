-- expect: reject types
-- expect-region: 26:22-26:25
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a5 + a4 + a1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1 + (m0 1) + a4
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 "0") + Bee.b1) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a4
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a2 + A.common + (m0 1)) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            Bee.b1 + a3 + A.a4
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
