-- expect: reject patterns
-- expect-region: 30:9-30:11
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + b1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            B.b1 + (m0 1) + B.common
    in
    case T1 of
        T1 ->
            y6

        T1 ->
            x5

        T2 ->
            x5
