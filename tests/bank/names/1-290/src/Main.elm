-- expect: reject names
-- expect-region: 23:36-23:42
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            A.a4 + b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            B.b1 + (m0 1) + A.a2 + common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + (m0 1)) x5
