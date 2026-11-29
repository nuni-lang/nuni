-- expect: reject syntax
module Main exposing (-- c
..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b2 + A.a5 + A.a5
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b3 + Bee.b1 + (m0 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.b3 + Bee.b2 + A.a4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + a2 + (m0 1)) x9
