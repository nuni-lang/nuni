-- expect: reject names
-- expect-region: 17:25-17:27
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a1 + b3) x1


m1 x3 =
    (\y4 -> y4 + (m0 1)) x3


m2 x5 =
    (\y6 -> y6 + B.b3 + zz) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a1 + a2 + B.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
