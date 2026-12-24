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
            A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + Bee.b2 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + (m0 1) + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
