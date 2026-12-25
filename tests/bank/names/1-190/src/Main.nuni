-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b2)
import Missing


m0 x1 =
    let
        y2 =
            a3 + a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a2 + A.a2
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + a3) x5


m3 x7 =
    (\y8 -> y8 + A.a2) x7


m4 x9 =
    let
        y10 =
            B.b2 + A.a3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
