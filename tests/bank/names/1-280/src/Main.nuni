-- expect: reject names
-- expect-region: 35:45-35:47
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b3 + Bee.b3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a4 + a2 + a3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b1 + a4
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.common + a1 + Bee.b1 + zz) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.a2 + (m1 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
