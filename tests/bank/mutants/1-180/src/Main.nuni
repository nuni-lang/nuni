-- expect: reject patterns
-- expect-region: 25:5-27:15
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b1)


m0 x1 =
    let
        y2 =
            A.a2 + B.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + B.b1
    in
    case T1 of
        T1 ->
            y4


m2 x5 =
    (\y6 -> y6 + B.b4 + (m0 1) + B.b4) x5


m3 x7 =
    (\y8 -> y8 + B.b2 + B.b3) x7


m4 x9 =
    (\y10 -> y10 + (m3 1) + A.a1) x9
