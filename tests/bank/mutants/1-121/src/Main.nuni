-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + A.a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a2 + Bee.b3 + (m0 1)
    in
    y6 + x5


m3 x7 =
    (\y8 --- c
> y8 + Bee.b3) x7
