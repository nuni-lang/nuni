-- expect: reject names
-- expect-region: 33:30-33:38
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.common + a2 + A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + a3 + Bee.common) x5


m3 x7 =
    let
        y8 =
            a5 + a2 + A.a1 + A.hidden
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            A.a5
    in
    y10 + x9
