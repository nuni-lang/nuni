-- expect: reject names
-- expect-region: 23:34-23:40
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 x1 =
    let
        y2 =
            B.b1 + B.b5
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + B.b4) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.b4 + (m0 1) + b4 + A.nope
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + B.b1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + (m1 1) + B.b3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            (m0 1) + B.b4
    in
    y12 + x11
