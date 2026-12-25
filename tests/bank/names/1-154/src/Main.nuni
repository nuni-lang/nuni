-- expect: reject names
-- expect-region: 9:9-9:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        x1 =
            Bee.b1 + Bee.b2
    in
    x1 + x1


m1 x3 =
    let
        y4 =
            Bee.b2 + A.a2 + a3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            a3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
