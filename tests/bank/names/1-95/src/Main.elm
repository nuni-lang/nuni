-- expect: reject names
-- expect-region: 27:9-27:11
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            B.b2 + A.common + a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        x5 =
            a2 + B.b1
    in
    x5 + x5
