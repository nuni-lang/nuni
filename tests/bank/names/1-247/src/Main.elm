-- expect: reject names
-- expect-region: 14:7-14:9
module Main exposing (..)

import A exposing (a3, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + b2 + A.a1 + A.a4) x1


m1 : Int -> Int
m1 x3 =
    (\x3 -> x3 + A.common + A.a3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.b2 + b2 + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m0 1) + B.b1 + A.a2
    in
    y8 + x7
