-- expect: reject names
-- expect-region: 10:27-10:35
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            A.a1 + A.a1 + A.hidden
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.common + a3 + A.a2) x3


m2 x5 =
    let
        y6 =
            (m0 1) + (m0 1)
    in
    y6 + x5
