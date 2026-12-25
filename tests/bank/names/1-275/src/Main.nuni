-- expect: reject names
-- expect-region: 22:38-22:44
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + B.b1) x1


m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            B.b5 + B.b2 + A.common + A.nope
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
            a2 + b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + (m1 1)) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.a1 + B.b3
    in
    y12 + x11
