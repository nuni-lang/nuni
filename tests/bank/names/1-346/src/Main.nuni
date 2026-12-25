-- expect: reject names
-- expect-region: 22:25-22:31
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.common + A.a1 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + B.b4 + A.nope) x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + B.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
