-- expect: reject names
-- expect-region: 14:13-14:16
module Main exposing (..)

import A exposing (a1, a3, a4, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            A.common + B.b2
    in
    case T1 of
        T1 ->
            Int y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a3 + (m0 1) + B.b4) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a1 + B.common + B.common
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + (m0 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            B.common + B.b2
    in
    y10 + x9
