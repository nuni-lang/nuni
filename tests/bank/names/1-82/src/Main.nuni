-- expect: reject names
-- expect-region: 32:38-32:44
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
            Bee.b3 + (m0 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1) + A.common + A.nope) x5
