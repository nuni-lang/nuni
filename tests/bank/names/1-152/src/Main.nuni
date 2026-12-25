-- expect: reject names
-- expect-region: 29:20-29:22
module Main exposing (..)

import A exposing (a1, a2, a3, a4, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.b2) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.b3 + zz
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + B.common + (m2 1) + (m2 1)) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + A.a4) x9
