-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B as Bee
import Missing


m0 x1 =
    (\y2 -> y2 + Bee.b4) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b4 + (m0 1) + Bee.b1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.b3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
