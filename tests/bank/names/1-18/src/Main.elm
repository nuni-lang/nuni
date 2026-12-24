-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b2)
import Missing


m0 x1 =
    let
        y2 =
            A.a2 + B.b2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + a2 + A.a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            a2 + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + A.common + B.common
    in
    y8 + x7
