-- expect: reject names
-- expect-region: 23:24-23:30
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            A.a2 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.common + common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a5 + a2 + (m0 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + a2) x7
