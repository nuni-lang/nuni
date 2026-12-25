-- expect: reject names
-- expect-region: 41:30-41:36
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a1 + a2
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
            A.common + a3
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a2 + a2 + A.nope) x7


m4 x9 =
    let
        y10 =
            (m1 1) + Bee.b2 + (m0 1)
    in
    y10 + x9
