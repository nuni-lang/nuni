-- expect: reject names
-- expect-region: 30:26-30:29
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.common + B.b4
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b1 + b3 + b3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + B.b4 + (m0_ 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            b3 + (m0 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            a1
    in
    y12 + x11
