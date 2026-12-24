-- expect: reject types
-- expect-region: 34:22-34:25
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    let
        y2 =
            a2 + A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + a1) x3


m2 x5 =
    let
        y6 =
            A.a3 + A.a1 + B.b3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m1 "0") + (m0 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a3 + B.b3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            (m3 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
