-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (T(..))
import B as Bee
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + A.a1 + Bee.b1) x5


m3 x7 =
    (\y8 -> y8 + A.common) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b5
    in
    y10 + x9
