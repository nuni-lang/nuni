-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1_ x3 =
    (\y4 -> y4 + B.common + B.b2) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.b4 + b3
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
            (m2 1) + (m0 1) + (m0 1)
    in
    y8 + x7
