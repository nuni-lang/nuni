-- expect: reject names
-- expect-region: 33:28-33:36
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + B.common) x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + b1 + A.a5) x5


m3 x7 =
    let
        y8 =
            a3 + a1 + a1 + A.hidden
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            B.b4 + B.b3 + (m2 1)
    in
    y10 + x9
