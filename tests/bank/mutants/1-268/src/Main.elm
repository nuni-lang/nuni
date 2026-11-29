-- expect: reject patterns
-- expect-region: 29:9-29:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a2 + Bee.b3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + Bee.b2 + a1) x3


m2 x5 =
    let
        y6 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b2 + Bee.b2 + Bee.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
