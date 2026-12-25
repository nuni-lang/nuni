-- expect: reject types
-- expect-region: 40:36-40:39
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + Bee.b2 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + a2 + (m2 1) + (m2 "0")) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a1) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            Bee.b2 + A.a1
    in
    y12 + x11
