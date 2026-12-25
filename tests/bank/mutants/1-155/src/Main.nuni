-- expect: reject syntax
-- expect-region: 20:7-20:8
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a4 + Bee.b4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


y6 m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a2 + A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a4 + a1 + (m1 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.b1) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + A.a3 + a4 + A.a1) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            a1 + a2
    in
    y12 + x11
