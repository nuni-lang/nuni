-- expect: reject names
-- expect-region: 26:12-26:14
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3 + A.a1 + Bee.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + A.a3 + a3 + (m0 1)) x3


m2 x5 =
    let
        y6 y6 =
            Bee.b2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
