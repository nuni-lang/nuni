-- expect: reject names
-- expect-region: 26:36-26:42
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b4 + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + A.nope) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b3 + B.b1 + B.b1
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            B.b4 + B.b2 + (m2 1)
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            B.b4 + b2 + A.a2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
