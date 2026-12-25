-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B as Bee
import Missing


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b3 + Bee.b4) x1


m1 x3 =
    let
        y4 =
            Bee.b2 + Bee.b2 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m0 1) + A.a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
