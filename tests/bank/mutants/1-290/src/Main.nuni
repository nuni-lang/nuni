-- expect: reject names
-- expect-region: 34:1-34:3
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b2 + b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b1 + A.a4
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + A.a3 + (m0 1) + (m0 1)) x5


m2 x5 =
    (\y6 -> y6 + A.a3 + (m0 1) + (m0 1)) x5
