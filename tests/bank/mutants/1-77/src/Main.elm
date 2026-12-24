-- expect: reject names
-- expect-region: 57:1-57:3
module Main exposing (..)

import A exposing (a3, a5, T(..))
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a5 + B.common + A.a2) x1


m1 x3 =
    (\y4 -> y4 + B.b2) x3


m2 x5 =
    let
        y6 =
            (m0 1) + B.b3 + b3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m0 1) + (m0 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a5 + B.b2
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            B.b2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            B.b2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
