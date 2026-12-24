-- expect: reject names
-- expect-region: 34:18-34:20
module Main exposing (..)

import A exposing (a2, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a3) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.common + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a2 + A.a1
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.b1 + A.a4 + a2) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a2 + zz
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
