-- expect: reject names
-- expect-region: 23:27-23:29
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + zz) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a1 + (m1 1) + B.b4
    in
    y8 + x7
