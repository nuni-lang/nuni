-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b3)
import Missing


m0 x1 =
    let
        y2 =
            b3 + B.b4 + a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + b3 + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + (m0 1) + (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + B.b5 + (m2 1) + B.b5) x9
