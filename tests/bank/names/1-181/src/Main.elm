-- expect: reject names
-- expect-region: 52:40-52:48
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a1 + Bee.b1 + a4) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + Bee.b3 + (m0 1) + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.common + A.a4
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            Bee.common + Bee.b4 + a4 + A.hidden
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
