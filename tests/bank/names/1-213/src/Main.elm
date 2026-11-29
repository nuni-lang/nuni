-- expect: reject names
-- expect-region: 43:23-43:29
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b2 + B.b2 + b3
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
            b3 + B.b3 + (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + b2) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a3 + a1 + b3) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            b1 + b1 + common
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            (m2 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
