-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b4)


m0 x1 =
    let
        y2 =
            B.b4 + A.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + A.a3 + A.a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1)
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            B.common + -- c
(m1 1)
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m4 1) + b4
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
