-- expect: reject names
-- expect-region: 3:39-3:46
module Main exposing (..)

import A exposing (a2, a3, a5, T(..), nothere)
import B exposing (b3)


m0 x1 =
    let
        y2 =
            A.a2 + A.a3 + a5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b3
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
            b3 + B.b4
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + B.common + B.b3) x11
