-- expect: reject names
-- expect-region: 27:9-27:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + a1 + Bee.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a3
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + a4 + Bee.b1 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        x7 =
            a3 + (m1 1) + (m0 1)
    in
    case T1 of
        T1 ->
            x7

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a2 + A.common + (m2 1)
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            A.a4 + a3 + a2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
