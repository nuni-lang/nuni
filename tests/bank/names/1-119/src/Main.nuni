-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b2)
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b2 + A.a4 + a3
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b1 + A.common + a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            a2 + (m0 1) + (m1 1)
    in
    y6 + x5
