-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + B.b2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a2
    in
    y4 + x3


m2 
x5 =
    let
        y6 =
            B.b2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.common + A.a2
    in
    y10 + x9


m5 x11 =
    (\y12 -> y12 + B.b1 + B.b3 + B.common) x11
