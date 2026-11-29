-- expect: reject types
-- expect-region: 32:13-32:15
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.common) x1


m1 x3 =
    let
        y4 =
            a3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> int
m2 x5 =
    let
        y6 =
            A.a1 + Bee.b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
