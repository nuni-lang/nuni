-- expect: reject patterns
-- expect-region: 31:9-31:11
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b1 + a2 + a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a1 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.b3 + A.common + b2
    in
    case T1 of
        T1 ->
            y6

        T1 ->
            x5

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            B.b1
    in
    y8 + x7
