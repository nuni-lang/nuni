-- expect: reject names
-- expect-region: 9:13-9:16
module Main exposing (..)

import A exposing (a5, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2_ + B.b4 + a5) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1 + A.a5 + B.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + a5 + A.a5
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m0 1)) x7
