-- expect: reject names
-- expect-region: 40:9-40:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a2 + Bee.b2 + Bee.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a2 + a1 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a2) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1)
    in
    y8 + x7


m4 x9 =
    let
        x9 =
            Bee.b2
    in
    case T1 of
        T1 ->
            x9

        T2 ->
            x9
