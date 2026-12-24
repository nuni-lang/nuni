-- expect: reject names
-- expect-region: 26:36-26:44
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a2 + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + A.hidden) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b4 + B.b2 + a1
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.a4 + B.b3 + (m2 1)
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            A.a4 + B.b1 + B.common
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
