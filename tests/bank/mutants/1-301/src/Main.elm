-- expect: reject names
-- expect-region: 57:14-57:17
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + B.common + a3) x1


m1 x3 =
    let
        y4 =
            B.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + A.a1 + B.b2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            B.b3 + B.b2 + B.b3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m1_ 1)
    in
    y12 + x11
