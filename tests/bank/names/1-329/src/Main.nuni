-- expect: reject names
-- expect-region: 20:40-20:42
module Main exposing (..)

import A exposing (a1, a3, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.common + a1 + A.a4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1) + Bee.b3 + zz
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + Bee.b5 + Bee.b5 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a4
    in
    y8 + x7
