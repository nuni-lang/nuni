-- expect: reject names
-- expect-region: 28:31-28:33
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a3 + A.a1 + Bee.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + Bee.b1 + Bee.common + Bee.b4) x3


m2 x5 =
    let
        y6 =
            (m0 1) + (m1 1) + zz
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + Bee.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
