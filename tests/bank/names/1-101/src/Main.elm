-- expect: reject names
-- expect-region: 37:40-37:42
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a1 + a1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1)) x5


m3 x7 =
    let
        y8 =
            B.b1 + A.common + (m0 1) + zz
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
