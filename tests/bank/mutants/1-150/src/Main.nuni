-- expect: reject types
-- expect-region: 30:24-30:26
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a1 + Bee.b1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            a4 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : int -> Int
m2 x5 =
    (\y6 -> y6 + A.a3) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
