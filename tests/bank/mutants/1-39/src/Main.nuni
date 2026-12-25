-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a2, a3, T(..))
import B exposing (b5)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + (m0 1) + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m0 1) + (m2 1) + (m2 1)) x7


M4 x9 =
    let
        y10 =
            B.b4
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            a2 + B.b1
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
