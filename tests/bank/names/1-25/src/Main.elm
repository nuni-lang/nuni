-- expect: reject names
-- expect-region: 51:6-51:10
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + a2 + a1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            Bee.b4 + (m0 1) + a1
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + (m1 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + Bee.common) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m1 1) + (m2 1) + (m3 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Nope -> Int
m5 x11 =
    (\y12 -> y12 + (m4 1) + (m4 1) + (m4 1)) x11
