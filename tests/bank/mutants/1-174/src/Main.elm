-- expect: reject patterns
-- expect-region: 12:5-14:15
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a4 + a3 + A.common
    in
    case T1 of
        T1 ->
            y2


m1 x3 =
    let
        y4 =
            (m0 1) + A.a5 + Bee.b3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + Bee.b3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + a1 + (m1 1) + A.a3) x7


m4 x9 =
    (\y10 -> y10 + Bee.b2 + a4) x9


m5 x11 =
    (\y12 -> y12 + (m2 1) + a3) x11
