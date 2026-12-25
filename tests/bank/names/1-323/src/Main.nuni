-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b3 + Bee.b4 + Bee.b1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + Bee.b3 + a2) x5


m3 x7 =
    let
        y8 =
            A.common + Bee.b2 + Bee.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            A.a2
    in
    y10 + x9
