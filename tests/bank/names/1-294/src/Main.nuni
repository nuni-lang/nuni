-- expect: reject names
-- expect-region: 3:35-3:42
module Main exposing (..)

import A exposing (a1, a3, T(..), nothere)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1) + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1) + (m0 1)) x5


m3 x7 =
    let
        y8 =
            (m2 1) + Bee.b1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
