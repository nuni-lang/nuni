-- expect: reject names
-- expect-region: 23:20-23:26
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 x1 =
    (\y2 -> y2 + B.b4 + b3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b3 + (m0 1) + B.common
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a2 + A.nope
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
