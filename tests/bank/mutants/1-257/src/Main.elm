-- expect: reject names
-- expect-region: 36:19-36:22
module Main exposing (..)

import A exposing (a3, T(..))
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a3 + a3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a3 + A.common + A.a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + A.a3 + A.a3
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m0_ 1)) x7
