-- expect: reject names
-- expect-region: 20:10-20:12
module Main exposing (..)

import A exposing (a2, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + a2 + a2
    in
    y2 + x1


m1 x3_ =
    let
        y4 =
            (m0 1) + a2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.b1 + Bee.b2 + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
