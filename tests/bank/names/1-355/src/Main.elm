-- expect: reject names
-- expect-region: 25:47-25:55
module Main exposing (..)

import A exposing (a3, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a5
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            Bee.b3 + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + Bee.common + Bee.b1 + A.a5 + A.hidden) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + Bee.b2 + (m2 1) + A.a3) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + A.a5) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.a1 + Bee.b3
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
