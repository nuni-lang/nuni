-- expect: reject names
-- expect-region: 22:9-22:11
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            a2 + A.a2 + a1
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + a1) x3


m2 : Int -> Int
m2 x5 =
    let
        x5 =
            B.b2 + (m0 1)
    in
    x5 + x5


m3 x7 =
    let
        y8 =
            B.b1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            (m0 1) + a2
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            b1 + a2 + A.common
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
