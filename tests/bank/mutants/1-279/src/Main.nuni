-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    let
        - y2 =
            B.common + A.a5 + B.b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3 + a3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m1 1) + a1 + a4) x7


m4 x9 =
    let
        y10 =
            A.common + B.b1 + B.b1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
