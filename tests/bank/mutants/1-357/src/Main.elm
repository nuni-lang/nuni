-- expect: reject syntax
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b5
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b3 + (m0 1)
    in
    y4 + x3


M2 x5 =
    (\y6 -> y6 + a2 + B.b3 + A.a3) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + B.b4 + (m2 1) + b1) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a2) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            B.b3 + B.b5
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
