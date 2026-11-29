-- expect: reject names
-- expect-region: 3:31-3:38
module Main exposing (..)

import A exposing (a2, T(..), nothere)
import B as Bee


m0 x1 =
    let
        y2 =
            a2 + A.a2 + Bee.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a2 + A.common + Bee.b2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a2 + A.a1) x7
