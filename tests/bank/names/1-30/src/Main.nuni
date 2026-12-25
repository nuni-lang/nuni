-- expect: reject names
-- expect-region: 15:9-15:11
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a1 + B.b3 + b2) x1


m1 : Int -> Int
m1 x3 =
    let
        x3 =
            B.common
    in
    case T1 of
        T1 ->
            x3

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a1 + B.b3 + (m0 1)) x5
