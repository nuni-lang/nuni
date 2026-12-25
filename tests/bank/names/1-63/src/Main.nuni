-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B as Bee
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3 + (m0 1) + a3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.common + Bee.b4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a2) x7
