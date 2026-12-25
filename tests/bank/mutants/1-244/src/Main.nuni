-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a1 + Bee.b3 + Bee.common
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.common + (m1 1) + Bee.b1
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + (m2 1) + A.a1 + Bee.b3) x9

 m5 x11 =
    let
        y12 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
