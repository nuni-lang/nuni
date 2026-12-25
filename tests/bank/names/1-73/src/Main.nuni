-- expect: reject names
-- expect-region: 10:44-10:52
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b1 + Bee.common + Bee.b1 + A.hidden
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a2 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + (m0 1)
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
            Bee.b1 + Bee.b3
    in
    y8 + x7
