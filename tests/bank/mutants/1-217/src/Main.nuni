-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b3 + Bee.b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + Bee.common) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a1 + Bee.b4 + a1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.common + a1
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            (m2 1)
    in
    case T1 of T1 ->
            y12

        T2 ->
            x11
