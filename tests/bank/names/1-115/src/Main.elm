-- expect: reject names
-- expect-region: 40:9-40:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b5) x1


m1 x3 =
    let
        y4 =
            a3 + A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        x7 =
            A.a2 + Bee.b1 + (m0 1)
    in
    x7 + x7


m4 x9 =
    (\y10 -> y10 + Bee.b4) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            a4
    in
    y12 + x11
